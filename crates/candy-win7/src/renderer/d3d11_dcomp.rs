//! Native Direct3D 11 + DirectComposition `egui` renderer for Windows 10/11.
//!
//! Key engineering properties:
//! - **Zero static `dcomp.dll` import**: `DCompositionCreateDevice` is loaded dynamically via
//!   `LoadLibraryW("dcomp.dll")` so the single `.exe` stays 100% Windows 7 SP1 PE-clean.
//! - **Zero runtime shader compilation**: DXBC bytecode is precompiled in `build.rs`.
//! - **Exact GPUI compositor parity**: `CreateSwapChainForComposition` + `DXGI_SWAP_EFFECT_FLIP_DISCARD`
//!   + `DXGI_ALPHA_MODE_PREMULTIPLIED` + `IDCompositionVisual`, compositing pixel-clean transparent
//!   HUD over `DualLayerHdrHost`'s 10-bit HDR `video_hwnd`.
//! - **Automatic Device-Lost recovery**: handles `DXGI_ERROR_DEVICE_REMOVED` / `DEVICE_RESET`
//!   (sleep/wake, driver reset, eGPU hotplug) cleanly without crashing or leaving a black window.

#![cfg(target_family = "windows")]

use crate::renderer::{RendererDiagnostics, RendererKind, UiRenderer, current_os_label};
use anyhow::{Context, Result, bail};
use egui::{ClippedPrimitive, ImageData, TextureFilter, TextureId, TextureOptions, TextureWrapMode};
use egui::epaint::{Primitive, Vertex};
use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::{offset_of, size_of, transmute};
use std::ptr;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL_10_0,
    D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
    D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_INDEX_BUFFER, D3D11_BIND_SHADER_RESOURCE,
    D3D11_BIND_VERTEX_BUFFER, D3D11_BLEND_DESC, D3D11_BLEND_INV_DEST_ALPHA,
    D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE, D3D11_BLEND_OP_ADD, D3D11_BOX, D3D11_BUFFER_DESC,
    D3D11_COLOR_WRITE_ENABLE_ALL, D3D11_COMPARISON_NEVER, D3D11_CPU_ACCESS_WRITE,
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CULL_NONE, D3D11_FILL_SOLID, D3D11_FILTER_MIN_MAG_MIP_LINEAR,
    D3D11_FILTER_MIN_MAG_MIP_POINT, D3D11_INPUT_ELEMENT_DESC, D3D11_INPUT_PER_VERTEX_DATA,
    D3D11_MAP_WRITE_DISCARD, D3D11_MAPPED_SUBRESOURCE, D3D11_RASTERIZER_DESC,
    D3D11_RENDER_TARGET_BLEND_DESC, D3D11_SAMPLER_DESC, D3D11_SDK_VERSION,
    D3D11_SHADER_RESOURCE_VIEW_DESC, D3D11_SHADER_RESOURCE_VIEW_DESC_0, D3D11_SRV_DIMENSION_TEXTURE2D,
    D3D11_SUBRESOURCE_DATA, D3D11_TEX2D_SRV, D3D11_TEXTURE_ADDRESS_CLAMP,
    D3D11_TEXTURE_ADDRESS_MIRROR, D3D11_TEXTURE_ADDRESS_WRAP, D3D11_TEXTURE2D_DESC,
    D3D11_USAGE_DEFAULT, D3D11_USAGE_DYNAMIC, D3D11_VIEWPORT, D3D11CreateDevice, ID3D11BlendState,
    ID3D11Buffer, ID3D11Device, ID3D11DeviceContext, ID3D11InputLayout, ID3D11PixelShader,
    ID3D11RasterizerState, ID3D11RenderTargetView, ID3D11SamplerState, ID3D11ShaderResourceView,
    ID3D11Texture2D, ID3D11VertexShader,
};
use windows::Win32::Graphics::DirectComposition::{
    IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM,
    DXGI_FORMAT_R32_UINT, DXGI_FORMAT_R32G32_FLOAT, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_DEVICE_RESET, DXGI_SCALING_STRETCH,
    DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_EFFECT_FLIP_DISCARD, DXGI_USAGE_RENDER_TARGET_OUTPUT,
    IDXGIDevice, IDXGIFactory2, IDXGISwapChain1,
};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::core::{GUID, HRESULT, Interface, s, w};

static EGUI_VS_DXBC: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/egui_vs.dxbc"));
static EGUI_PS_DXBC: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/egui_ps.dxbc"));

type FnDCompositionCreateDevice = unsafe extern "system" fn(
    dxgi_device: *mut c_void,
    iid: *const GUID,
    dcomp_device: *mut *mut c_void,
) -> HRESULT;

#[repr(C)]
#[derive(Clone, Copy)]
struct ScreenUniform {
    screen_size_points: [f32; 2],
    _pad: [f32; 2],
}

struct ManagedTexture {
    texture: ID3D11Texture2D,
    srv: ID3D11ShaderResourceView,
    width: u32,
    height: u32,
    options: TextureOptions,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct SamplerKey {
    linear: bool,
    wrap: u8,
}

impl SamplerKey {
    fn from_options(opts: TextureOptions) -> Self {
        let linear = matches!(opts.magnification, TextureFilter::Linear)
            || matches!(opts.minification, TextureFilter::Linear);
        let wrap = match opts.wrap_mode {
            TextureWrapMode::ClampToEdge => 0,
            TextureWrapMode::Repeat => 1,
            TextureWrapMode::MirroredRepeat => 2,
        };
        Self { linear, wrap }
    }
}

/// Runtime probe for `dcomp.dll!DCompositionCreateDevice` without static linkage.
pub fn is_dcomp_available() -> bool {
    load_dcomp_create_fn().is_some()
}

fn load_dcomp_create_fn() -> Option<FnDCompositionCreateDevice> {
    unsafe {
        let hmod = LoadLibraryW(w!("dcomp.dll")).ok()?;
        let proc = GetProcAddress(hmod, s!("DCompositionCreateDevice"))?;
        Some(transmute::<
            unsafe extern "system" fn() -> isize,
            FnDCompositionCreateDevice,
        >(proc))
    }
}

pub struct D3d11DcompRenderer {
    hwnd: HWND,
    width: u32,
    height: u32,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    swap_chain: IDXGISwapChain1,
    rtv: Option<ID3D11RenderTargetView>,
    dcomp_device: IDCompositionDevice,
    _dcomp_target: IDCompositionTarget,
    _dcomp_visual: IDCompositionVisual,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    input_layout: ID3D11InputLayout,
    blend_state: ID3D11BlendState,
    rasterizer_state: ID3D11RasterizerState,
    uniform_buf: ID3D11Buffer,
    vb: Option<ID3D11Buffer>,
    vb_capacity: usize,
    ib: Option<ID3D11Buffer>,
    ib_capacity: usize,
    samplers: HashMap<SamplerKey, ID3D11SamplerState>,
    textures: HashMap<TextureId, ManagedTexture>,
    adapter_name: String,
    vendor_name: String,
    feature_level_label: String,
    needs_texture_reload: bool,
}

impl D3d11DcompRenderer {
    pub fn new(hwnd_raw: isize, width: u32, height: u32) -> Result<Self> {
        let hwnd = HWND(hwnd_raw as *mut c_void);
        let w = width.max(1);
        let h = height.max(1);
        let (
            device,
            context,
            swap_chain,
            rtv,
            dcomp_device,
            dcomp_target,
            dcomp_visual,
            vs,
            ps,
            input_layout,
            blend_state,
            rasterizer_state,
            uniform_buf,
            adapter_name,
            vendor_name,
            feature_level_label,
        ) = create_d3d11_dcomp_resources(hwnd, w, h)?;

        Ok(Self {
            hwnd,
            width: w,
            height: h,
            device,
            context,
            swap_chain,
            rtv: Some(rtv),
            dcomp_device,
            _dcomp_target: dcomp_target,
            _dcomp_visual: dcomp_visual,
            vs,
            ps,
            input_layout,
            blend_state,
            rasterizer_state,
            uniform_buf,
            vb: None,
            vb_capacity: 0,
            ib: None,
            ib_capacity: 0,
            samplers: HashMap::new(),
            textures: HashMap::new(),
            adapter_name,
            vendor_name,
            feature_level_label,
            needs_texture_reload: false,
        })
    }

    fn recover_device_lost(&mut self) -> Result<()> {
        tracing::warn!("D3D11 device lost — rebuilding D3D11 + DirectComposition pipeline");
        self.rtv = None;
        self.vb = None;
        self.vb_capacity = 0;
        self.ib = None;
        self.ib_capacity = 0;
        self.samplers.clear();
        self.textures.clear();

        let (
            device,
            context,
            swap_chain,
            rtv,
            dcomp_device,
            dcomp_target,
            dcomp_visual,
            vs,
            ps,
            input_layout,
            blend_state,
            rasterizer_state,
            uniform_buf,
            adapter_name,
            vendor_name,
            feature_level_label,
        ) = create_d3d11_dcomp_resources(self.hwnd, self.width.max(1), self.height.max(1))?;

        self.device = device;
        self.context = context;
        self.swap_chain = swap_chain;
        self.rtv = Some(rtv);
        self.dcomp_device = dcomp_device;
        self._dcomp_target = dcomp_target;
        self._dcomp_visual = dcomp_visual;
        self.vs = vs;
        self.ps = ps;
        self.input_layout = input_layout;
        self.blend_state = blend_state;
        self.rasterizer_state = rasterizer_state;
        self.uniform_buf = uniform_buf;
        self.adapter_name = adapter_name;
        self.vendor_name = vendor_name;
        self.feature_level_label = feature_level_label;
        self.needs_texture_reload = true;
        Ok(())
    }

    fn sampler_for(&mut self, opts: TextureOptions) -> Result<ID3D11SamplerState> {
        let key = SamplerKey::from_options(opts);
        if let Some(s) = self.samplers.get(&key) {
            return Ok(s.clone());
        }
        let addr = match key.wrap {
            1 => D3D11_TEXTURE_ADDRESS_WRAP,
            2 => D3D11_TEXTURE_ADDRESS_MIRROR,
            _ => D3D11_TEXTURE_ADDRESS_CLAMP,
        };
        let desc = D3D11_SAMPLER_DESC {
            Filter: if key.linear {
                D3D11_FILTER_MIN_MAG_MIP_LINEAR
            } else {
                D3D11_FILTER_MIN_MAG_MIP_POINT
            },
            AddressU: addr,
            AddressV: addr,
            AddressW: addr,
            MipLODBias: 0.0,
            MaxAnisotropy: 1,
            ComparisonFunc: D3D11_COMPARISON_NEVER,
            BorderColor: [0.0; 4],
            MinLOD: 0.0,
            MaxLOD: f32::MAX,
        };
        let mut sampler: Option<ID3D11SamplerState> = None;
        unsafe { self.device.CreateSamplerState(&desc, Some(&mut sampler)) }
            .context("CreateSamplerState")?;
        let sampler = sampler.context("null sampler")?;
        self.samplers.insert(key, sampler.clone());
        Ok(sampler)
    }

    fn apply_texture_delta(
        &mut self,
        id: TextureId,
        delta: &egui::epaint::ImageDelta,
    ) -> Result<()> {
        let (w, h, bytes): (u32, u32, &[u8]) = match &delta.image {
            ImageData::Color(image) => {
                let [iw, ih] = image.resolution();
                let pixels = image.pixels();
                // SAFETY: `Color32` is `#[repr(C)]` `[u8; 4]` (sRGBA premultiplied).
                let raw = unsafe {
                    std::slice::from_raw_parts(
                        pixels.as_ptr().cast::<u8>(),
                        std::mem::size_of_val(pixels),
                    )
                };
                (iw as u32, ih as u32, raw)
            }
        };
        if w == 0 || h == 0 {
            return Ok(());
        }

        if let Some([x, y]) = delta.pos
            && let Some(existing) = self.textures.get_mut(&id)
            && (x as u32 + w) <= existing.width
            && (y as u32 + h) <= existing.height
        {
            let dst_box = D3D11_BOX {
                left: x as u32,
                top: y as u32,
                front: 0,
                right: x as u32 + w,
                bottom: y as u32 + h,
                back: 1,
            };
            unsafe {
                self.context.UpdateSubresource(
                    &existing.texture,
                    0,
                    Some(&dst_box),
                    bytes.as_ptr().cast(),
                    w * 4,
                    0,
                );
            }
            existing.options = delta.options;
            return Ok(());
        }

        let tex_desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let init_data = D3D11_SUBRESOURCE_DATA {
            pSysMem: bytes.as_ptr().cast(),
            SysMemPitch: w * 4,
            SysMemSlicePitch: 0,
        };
        let mut texture: Option<ID3D11Texture2D> = None;
        unsafe {
            self.device
                .CreateTexture2D(&tex_desc, Some(&init_data), Some(&mut texture))
        }
        .context("CreateTexture2D")?;
        let texture = texture.context("null ID3D11Texture2D")?;

        let srv_desc = D3D11_SHADER_RESOURCE_VIEW_DESC {
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            ViewDimension: D3D11_SRV_DIMENSION_TEXTURE2D,
            Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                Texture2D: D3D11_TEX2D_SRV {
                    MostDetailedMip: 0,
                    MipLevels: 1,
                },
            },
        };
        let mut srv: Option<ID3D11ShaderResourceView> = None;
        unsafe {
            self.device
                .CreateShaderResourceView(&texture, Some(&srv_desc), Some(&mut srv))
        }
        .context("CreateShaderResourceView")?;
        let srv = srv.context("null ID3D11ShaderResourceView")?;

        self.textures.insert(
            id,
            ManagedTexture {
                texture,
                srv,
                width: w,
                height: h,
                options: delta.options,
            },
        );
        Ok(())
    }

    fn ensure_vertex_buffer(&mut self, needed: usize) -> Result<ID3D11Buffer> {
        if needed > self.vb_capacity || self.vb.is_none() {
            let cap = needed.max(4096).next_power_of_two();
            let desc = D3D11_BUFFER_DESC {
                ByteWidth: (cap * size_of::<Vertex>()) as u32,
                Usage: D3D11_USAGE_DYNAMIC,
                BindFlags: D3D11_BIND_VERTEX_BUFFER.0 as u32,
                CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                MiscFlags: 0,
                StructureByteStride: 0,
            };
            let mut buf: Option<ID3D11Buffer> = None;
            unsafe { self.device.CreateBuffer(&desc, None, Some(&mut buf)) }
                .context("CreateBuffer(VB)")?;
            self.vb = buf;
            self.vb_capacity = cap;
        }
        self.vb.clone().context("missing vertex buffer")
    }

    fn ensure_index_buffer(&mut self, needed: usize) -> Result<ID3D11Buffer> {
        if needed > self.ib_capacity || self.ib.is_none() {
            let cap = needed.max(8192).next_power_of_two();
            let desc = D3D11_BUFFER_DESC {
                ByteWidth: (cap * size_of::<u32>()) as u32,
                Usage: D3D11_USAGE_DYNAMIC,
                BindFlags: D3D11_BIND_INDEX_BUFFER.0 as u32,
                CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                MiscFlags: 0,
                StructureByteStride: 0,
            };
            let mut buf: Option<ID3D11Buffer> = None;
            unsafe { self.device.CreateBuffer(&desc, None, Some(&mut buf)) }
                .context("CreateBuffer(IB)")?;
            self.ib = buf;
            self.ib_capacity = cap;
        }
        self.ib.clone().context("missing index buffer")
    }
}

impl UiRenderer for D3d11DcompRenderer {
    fn kind(&self) -> RendererKind {
        RendererKind::D3d11Dcomp
    }

    fn diagnostics(&self) -> RendererDiagnostics {
        RendererDiagnostics {
            kind: RendererKind::D3d11Dcomp,
            backend_label: format!(
                "D3D11 + DirectComposition ({}) · 10-bit HDR 双层直通",
                self.feature_level_label
            ),
            vendor: self.vendor_name.clone(),
            renderer: self.adapter_name.clone(),
            version: self.feature_level_label.clone(),
            os_label: current_os_label(),
            hdr_passthrough_active: true,
        }
    }

    fn resize(&mut self, width_px: u32, height_px: u32) {
        let w = width_px.max(1);
        let h = height_px.max(1);
        if w == self.width && h == self.height {
            return;
        }
        self.width = w;
        self.height = h;
        unsafe {
            self.context.OMSetRenderTargets(None, None);
        }
        self.rtv = None;
        if let Err(err) = unsafe {
            self.swap_chain.ResizeBuffers(
                2,
                w,
                h,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                windows::Win32::Graphics::Dxgi::DXGI_SWAP_CHAIN_FLAG(0),
            )
        } {
            tracing::warn!("DXGI ResizeBuffers failed ({err:?}); attempting device recovery");
            let _ = self.recover_device_lost();
            return;
        }
        if let Ok(rtv) = create_backbuffer_rtv(&self.device, &self.swap_chain) {
            self.rtv = Some(rtv);
        }
        let _ = unsafe { self.dcomp_device.Commit() };
    }

    fn paint(
        &mut self,
        clear_rgba: [f32; 4],
        pixels_per_point: f32,
        clipped_primitives: &[ClippedPrimitive],
        textures_delta: &mut egui::TexturesDelta,
    ) -> Result<()> {
        for (id, deltas) in textures_delta.set.drain() {
            for delta in deltas {
                self.apply_texture_delta(id, &delta)?;
            }
        }

        let Some(rtv) = self.rtv.clone() else {
            return Ok(());
        };
        let ppp = pixels_per_point.max(0.5);
        let w_px = self.width.max(1);
        let h_px = self.height.max(1);

        // Update screen-size constant buffer in logical points.
        let uniform = ScreenUniform {
            screen_size_points: [w_px as f32 / ppp, h_px as f32 / ppp],
            _pad: [0.0; 2],
        };
        unsafe {
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            if self
                .context
                .Map(&self.uniform_buf, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped))
                .is_ok()
            {
                ptr::copy_nonoverlapping(
                    (&uniform as *const ScreenUniform).cast::<u8>(),
                    mapped.pData.cast::<u8>(),
                    size_of::<ScreenUniform>(),
                );
                self.context.Unmap(&self.uniform_buf, 0);
            }
        }

        // Batch all mesh vertices & indices into single dynamic uploads per frame (zero per-mesh Map overhead!).
        let mut total_verts = 0usize;
        let mut total_indices = 0usize;
        for cp in clipped_primitives {
            if let Primitive::Mesh(mesh) = &cp.primitive {
                total_verts += mesh.vertices.len();
                total_indices += mesh.indices.len();
            }
        }

        // Premultiply clear color for `DXGI_ALPHA_MODE_PREMULTIPLIED`!
        let clear_premul = [
            clear_rgba[0] * clear_rgba[3],
            clear_rgba[1] * clear_rgba[3],
            clear_rgba[2] * clear_rgba[3],
            clear_rgba[3],
        ];

        unsafe {
            self.context.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
            self.context.ClearRenderTargetView(&rtv, &clear_premul);

            let vp = D3D11_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: w_px as f32,
                Height: h_px as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            };
            self.context.RSSetViewports(Some(&[vp]));
            self.context.RSSetState(&self.rasterizer_state);
            self.context
                .OMSetBlendState(&self.blend_state, Some(&[0.0; 4]), u32::MAX);
            self.context
                .IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            self.context.IASetInputLayout(&self.input_layout);
            self.context.VSSetShader(&self.vs, None);
            self.context
                .VSSetConstantBuffers(0, Some(&[Some(self.uniform_buf.clone())]));
            self.context.PSSetShader(&self.ps, None);
        }

        if total_verts > 0 && total_indices > 0 {
            let vb = self.ensure_vertex_buffer(total_verts)?;
            let ib = self.ensure_index_buffer(total_indices)?;

            unsafe {
                let mut v_map = D3D11_MAPPED_SUBRESOURCE::default();
                let mut i_map = D3D11_MAPPED_SUBRESOURCE::default();
                self.context
                    .Map(&vb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut v_map))
                    .context("Map VB")?;
                self.context
                    .Map(&ib, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut i_map))
                    .context("Map IB")?;

                let v_dst = v_map.pData.cast::<Vertex>();
                let i_dst = i_map.pData.cast::<u32>();
                let mut v_off = 0usize;
                let mut i_off = 0usize;

                for cp in clipped_primitives {
                    if let Primitive::Mesh(mesh) = &cp.primitive {
                        if mesh.vertices.is_empty() || mesh.indices.is_empty() {
                            continue;
                        }
                        ptr::copy_nonoverlapping(
                            mesh.vertices.as_ptr(),
                            v_dst.add(v_off),
                            mesh.vertices.len(),
                        );
                        ptr::copy_nonoverlapping(
                            mesh.indices.as_ptr(),
                            i_dst.add(i_off),
                            mesh.indices.len(),
                        );
                        v_off += mesh.vertices.len();
                        i_off += mesh.indices.len();
                    }
                }
                self.context.Unmap(&vb, 0);
                self.context.Unmap(&ib, 0);

                let stride = size_of::<Vertex>() as u32;
                let offset = 0u32;
                self.context
                    .IASetVertexBuffers(0, 1, Some(&Some(vb)), Some(&stride), Some(&offset));
                self.context
                    .IASetIndexBuffer(&ib, DXGI_FORMAT_R32_UINT, 0);
            }

            let mut v_base = 0i32;
            let mut i_start = 0u32;
            for cp in clipped_primitives {
                let Primitive::Mesh(mesh) = &cp.primitive else {
                    continue;
                };
                if mesh.vertices.is_empty() || mesh.indices.is_empty() {
                    continue;
                }
                let clip_l = (cp.clip_rect.min.x * ppp).round().clamp(0.0, w_px as f32) as i32;
                let clip_t = (cp.clip_rect.min.y * ppp).round().clamp(0.0, h_px as f32) as i32;
                let clip_r = (cp.clip_rect.max.x * ppp).round().clamp(0.0, w_px as f32) as i32;
                let clip_b = (cp.clip_rect.max.y * ppp).round().clamp(0.0, h_px as f32) as i32;

                if clip_r > clip_l
                    && clip_b > clip_t
                    && let Some((srv, opts)) = self
                        .textures
                        .get(&mesh.texture_id)
                        .map(|t| (t.srv.clone(), t.options))
                {
                    let sampler = self.sampler_for(opts)?;
                    let scissor = RECT {
                        left: clip_l,
                        top: clip_t,
                        right: clip_r,
                        bottom: clip_b,
                    };
                    unsafe {
                        self.context.RSSetScissorRects(Some(&[scissor]));
                        self.context.PSSetShaderResources(0, Some(&[Some(srv)]));
                        self.context.PSSetSamplers(0, Some(&[Some(sampler)]));
                        self.context.DrawIndexed(
                            mesh.indices.len() as u32,
                            i_start,
                            v_base,
                        );
                    }
                }
                v_base += mesh.vertices.len() as i32;
                i_start += mesh.indices.len() as u32;
            }
        }

        let present_hr = unsafe {
            self.swap_chain
                .Present(1, windows::Win32::Graphics::Dxgi::DXGI_PRESENT(0))
        };
        if present_hr == DXGI_ERROR_DEVICE_REMOVED || present_hr == DXGI_ERROR_DEVICE_RESET {
            self.recover_device_lost()?;
        } else if present_hr.is_err() {
            tracing::debug!("DXGI Present returned {:?}", present_hr);
        }

        for id in textures_delta.free.drain(..) {
            self.textures.remove(&id);
        }
        Ok(())
    }

    fn take_needs_texture_reload(&mut self) -> bool {
        std::mem::take(&mut self.needs_texture_reload)
    }
}

#[allow(clippy::type_complexity)]
fn create_d3d11_dcomp_resources(
    hwnd: HWND,
    width: u32,
    height: u32,
) -> Result<(
    ID3D11Device,
    ID3D11DeviceContext,
    IDXGISwapChain1,
    ID3D11RenderTargetView,
    IDCompositionDevice,
    IDCompositionTarget,
    IDCompositionVisual,
    ID3D11VertexShader,
    ID3D11PixelShader,
    ID3D11InputLayout,
    ID3D11BlendState,
    ID3D11RasterizerState,
    ID3D11Buffer,
    String,
    String,
    String,
)> {
    let dcomp_create = load_dcomp_create_fn()
        .context("dcomp.dll!DCompositionCreateDevice unavailable on this OS")?;

    let levels = [
        D3D_FEATURE_LEVEL_11_1,
        D3D_FEATURE_LEVEL_11_0,
        D3D_FEATURE_LEVEL_10_1,
        D3D_FEATURE_LEVEL_10_0,
    ];
    let mut device: Option<ID3D11Device> = None;
    let mut context: Option<ID3D11DeviceContext> = None;
    let mut achieved = D3D_FEATURE_LEVEL_11_0;

    let mut created = unsafe {
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            windows::Win32::Foundation::HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            Some(&levels),
            D3D11_SDK_VERSION,
            Some(&mut device),
            Some(&mut achieved),
            Some(&mut context),
        )
    };
    if created.is_err() {
        created = unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_WARP,
                windows::Win32::Foundation::HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&levels),
                D3D11_SDK_VERSION,
                Some(&mut device),
                Some(&mut achieved),
                Some(&mut context),
            )
        };
    }
    created.context("D3D11CreateDevice failed")?;
    let device = device.context("null ID3D11Device")?;
    let context = context.context("null ID3D11DeviceContext")?;

    let dxgi_device: IDXGIDevice = device.cast().context("cast IDXGIDevice")?;
    let adapter = unsafe { dxgi_device.GetAdapter() }.context("GetAdapter")?;
    let adapter_desc = unsafe { adapter.GetDesc() }.ok();
    let adapter_name = adapter_desc
        .as_ref()
        .map(|d| {
            let len = d
                .Description
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(d.Description.len());
            String::from_utf16_lossy(&d.Description[..len])
        })
        .unwrap_or_else(|| "Direct3D 11 GPU".into());
    let vendor_name = match adapter_desc.as_ref().map(|d| d.VendorId) {
        Some(0x10DE) => "NVIDIA".into(),
        Some(0x1002) => "AMD".into(),
        Some(0x8086) => "Intel".into(),
        Some(0x1414) => "Microsoft WARP".into(),
        Some(v) => format!("PCI 0x{v:04X}"),
        None => "DirectX".into(),
    };
    let feature_level_label = match achieved {
        D3D_FEATURE_LEVEL_11_1 => "FL 11.1".into(),
        D3D_FEATURE_LEVEL_11_0 => "FL 11.0".into(),
        D3D_FEATURE_LEVEL_10_1 => "FL 10.1".into(),
        _ => "FL 10.0".into(),
    };

    let factory: IDXGIFactory2 = unsafe { adapter.GetParent() }.context("GetParent IDXGIFactory2")?;

    let sc_desc = DXGI_SWAP_CHAIN_DESC1 {
        Width: width.max(1),
        Height: height.max(1),
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        Stereo: false.into(),
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
        BufferCount: 2,
        Scaling: DXGI_SCALING_STRETCH,
        SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
        AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
        Flags: 0,
    };
    let swap_chain = unsafe { factory.CreateSwapChainForComposition(&device, &sc_desc, None) }
        .context("CreateSwapChainForComposition")?;

    let mut dcomp_raw: *mut c_void = ptr::null_mut();
    let hr = unsafe { dcomp_create(dxgi_device.as_raw(), &IDCompositionDevice::IID, &mut dcomp_raw) };
    if hr.is_err() || dcomp_raw.is_null() {
        bail!("DCompositionCreateDevice failed ({hr:?})");
    }
    let dcomp_device: IDCompositionDevice = unsafe { IDCompositionDevice::from_raw(dcomp_raw) };
    let dcomp_target = unsafe { dcomp_device.CreateTargetForHwnd(hwnd, true) }
        .context("CreateTargetForHwnd")?;
    let dcomp_visual = unsafe { dcomp_device.CreateVisual() }.context("CreateVisual")?;
    unsafe {
        dcomp_visual
            .SetContent(&swap_chain)
            .context("Visual::SetContent")?;
        dcomp_target
            .SetRoot(&dcomp_visual)
            .context("Target::SetRoot")?;
        dcomp_device.Commit().context("DComp::Commit")?;
    }

    let rtv = create_backbuffer_rtv(&device, &swap_chain)?;

    let mut vs: Option<ID3D11VertexShader> = None;
    unsafe { device.CreateVertexShader(EGUI_VS_DXBC, None, Some(&mut vs)) }
        .context("CreateVertexShader")?;
    let vs = vs.context("null VS")?;

    let mut ps: Option<ID3D11PixelShader> = None;
    unsafe { device.CreatePixelShader(EGUI_PS_DXBC, None, Some(&mut ps)) }
        .context("CreatePixelShader")?;
    let ps = ps.context("null PS")?;

    let layout_elems = [
        D3D11_INPUT_ELEMENT_DESC {
            SemanticName: s!("POSITION"),
            SemanticIndex: 0,
            Format: DXGI_FORMAT_R32G32_FLOAT,
            InputSlot: 0,
            AlignedByteOffset: offset_of!(Vertex, pos) as u32,
            InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
            InstanceDataStepRate: 0,
        },
        D3D11_INPUT_ELEMENT_DESC {
            SemanticName: s!("TEXCOORD"),
            SemanticIndex: 0,
            Format: DXGI_FORMAT_R32G32_FLOAT,
            InputSlot: 0,
            AlignedByteOffset: offset_of!(Vertex, uv) as u32,
            InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
            InstanceDataStepRate: 0,
        },
        D3D11_INPUT_ELEMENT_DESC {
            SemanticName: s!("COLOR"),
            SemanticIndex: 0,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            InputSlot: 0,
            AlignedByteOffset: offset_of!(Vertex, color) as u32,
            InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
            InstanceDataStepRate: 0,
        },
    ];
    let mut input_layout: Option<ID3D11InputLayout> = None;
    unsafe { device.CreateInputLayout(&layout_elems, EGUI_VS_DXBC, Some(&mut input_layout)) }
        .context("CreateInputLayout")?;
    let input_layout = input_layout.context("null InputLayout")?;

    let blend_desc = D3D11_BLEND_DESC {
        AlphaToCoverageEnable: false.into(),
        IndependentBlendEnable: false.into(),
        RenderTarget: [
            D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_ONE,
                DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_INV_DEST_ALPHA,
                DestBlendAlpha: D3D11_BLEND_ONE,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            },
            D3D11_RENDER_TARGET_BLEND_DESC::default(),
            D3D11_RENDER_TARGET_BLEND_DESC::default(),
            D3D11_RENDER_TARGET_BLEND_DESC::default(),
            D3D11_RENDER_TARGET_BLEND_DESC::default(),
            D3D11_RENDER_TARGET_BLEND_DESC::default(),
            D3D11_RENDER_TARGET_BLEND_DESC::default(),
            D3D11_RENDER_TARGET_BLEND_DESC::default(),
        ],
    };
    let mut blend_state: Option<ID3D11BlendState> = None;
    unsafe { device.CreateBlendState(&blend_desc, Some(&mut blend_state)) }
        .context("CreateBlendState")?;
    let blend_state = blend_state.context("null BlendState")?;

    let rast_desc = D3D11_RASTERIZER_DESC {
        FillMode: D3D11_FILL_SOLID,
        CullMode: D3D11_CULL_NONE,
        FrontCounterClockwise: false.into(),
        DepthBias: 0,
        DepthBiasClamp: 0.0,
        SlopeScaledDepthBias: 0.0,
        DepthClipEnable: true.into(),
        ScissorEnable: true.into(),
        MultisampleEnable: false.into(),
        AntialiasedLineEnable: false.into(),
    };
    let mut rasterizer_state: Option<ID3D11RasterizerState> = None;
    unsafe { device.CreateRasterizerState(&rast_desc, Some(&mut rasterizer_state)) }
        .context("CreateRasterizerState")?;
    let rasterizer_state = rasterizer_state.context("null RasterizerState")?;

    let cb_desc = D3D11_BUFFER_DESC {
        ByteWidth: size_of::<ScreenUniform>() as u32,
        Usage: D3D11_USAGE_DYNAMIC,
        BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
        CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
        MiscFlags: 0,
        StructureByteStride: 0,
    };
    let mut uniform_buf: Option<ID3D11Buffer> = None;
    unsafe { device.CreateBuffer(&cb_desc, None, Some(&mut uniform_buf)) }
        .context("CreateBuffer(CB)")?;
    let uniform_buf = uniform_buf.context("null ConstantBuffer")?;

    Ok((
        device,
        context,
        swap_chain,
        rtv,
        dcomp_device,
        dcomp_target,
        dcomp_visual,
        vs,
        ps,
        input_layout,
        blend_state,
        rasterizer_state,
        uniform_buf,
        adapter_name,
        vendor_name,
        feature_level_label,
    ))
}

fn create_backbuffer_rtv(
    device: &ID3D11Device,
    swap_chain: &IDXGISwapChain1,
) -> Result<ID3D11RenderTargetView> {
    let backbuffer: ID3D11Texture2D = unsafe { swap_chain.GetBuffer(0) }.context("GetBuffer(0)")?;
    let mut rtv: Option<ID3D11RenderTargetView> = None;
    unsafe { device.CreateRenderTargetView(&backbuffer, None, Some(&mut rtv)) }
        .context("CreateRenderTargetView")?;
    rtv.context("null RenderTargetView")
}
