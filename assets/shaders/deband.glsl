//!HOOK MAIN
//!BIND HOOKED
//!DESC CandyPlayer Lightweight Cinema Deband Shader

vec4 hook() {
    vec2 pt = HOOKED_pt;
    vec4 center = HOOKED_tex(HOOKED_pos);
    vec4 avg = (
        HOOKED_tex(HOOKED_pos + vec2( pt.x,  pt.y) * 2.5) +
        HOOKED_tex(HOOKED_pos + vec2(-pt.x,  pt.y) * 2.5) +
        HOOKED_tex(HOOKED_pos + vec2( pt.x, -pt.y) * 2.5) +
        HOOKED_tex(HOOKED_pos + vec2(-pt.x, -pt.y) * 2.5)
    ) * 0.25;
    vec3 diff = abs(center.rgb - avg.rgb);
    float mask = step(max(max(diff.r, diff.g), diff.b), 0.014);
    return vec4(mix(center.rgb, avg.rgb, mask * 0.65), center.a);
}
