import * as THREE from "three";

// Lattice cells across a pixel's footprint, per axis, at most: a pixel reads at most (SPRITE_TAPS + 1)² texels.
const SPRITE_TAPS = 8;
// Texels the averaged box is narrower than a pixel's footprint: it keeps a sprite near its own size as sharp as its
// nearest texels would, and is too little to lose a texel between two pixels.
const SPRITE_SHARPEN = 0.5;

/**
 * GLSL ES 3.0 for `vec4 spriteSample(sampler2D map, vec2 uv, vec4 rect)`: a sprite's colour at `uv`, straight (not
 * premultiplied), and how much of the pixel it covers as alpha. `rect` is the sprite's box of `map` in UV, `u0 v0 u1
 * v1`; outside it the sprite is empty. The including shader declares `vec4 spriteTexel(ivec2 texel)` first: that
 * texel's colour and coverage.
 *
 * Magnified, a pixel takes its nearest texel, so sprites stay crisp up close. Minified, it averages every texel its
 * footprint covers, weighted by overlap, so a sprite smaller than its texels neither shimmers nor drops out as it moves
 * a fraction of a pixel. Past {@link SPRITE_TAPS} texels across, it averages one texel per cell of a lattice fixed to
 * the sprite, which keeps it steady too.
 */
export const SPRITE_SAMPLE_GLSL = `
vec4 spriteSample(sampler2D map, vec2 uv, vec4 rect) {
    vec2 size = vec2(textureSize(map, 0));
    vec2 p = uv * size;
    vec2 foot = abs(dFdx(p)) + abs(dFdy(p));
    vec4 r = rect * size.xyxy;
    if (max(foot.x, foot.y) <= 1.0) {
        vec2 q = floor(p);
        if (q.x < r.x || q.y < r.y || q.x >= r.z || q.y >= r.w) return vec4(0.0);
        return spriteTexel(ivec2(q));
    }
    foot = max(foot - ${SPRITE_SHARPEN}, vec2(1.0));
    vec2 lo = max(p - 0.5 * foot, r.xy);
    vec2 hi = min(p + 0.5 * foot, r.zw);
    if (lo.x >= hi.x || lo.y >= hi.y) return vec4(0.0);
    vec2 cell = ceil(foot / ${SPRITE_TAPS}.0);
    vec2 k0 = floor((lo - r.xy) / cell);
    vec4 sum = vec4(0.0);
    for (int j = 0; j <= ${SPRITE_TAPS}; j++) {
        float y0 = r.y + (k0.y + float(j)) * cell.y;
        if (y0 >= hi.y) break;
        float wy = min(y0 + cell.y, hi.y) - max(y0, lo.y);
        int ty = int(min(y0 + floor(cell.y * 0.5), r.w - 1.0));
        for (int i = 0; i <= ${SPRITE_TAPS}; i++) {
            float x0 = r.x + (k0.x + float(i)) * cell.x;
            if (x0 >= hi.x) break;
            float wx = min(x0 + cell.x, hi.x) - max(x0, lo.x);
            vec4 t = spriteTexel(ivec2(int(min(x0 + floor(cell.x * 0.5), r.z - 1.0)), ty));
            float w = wx * wy * t.a;
            sum += vec4(t.rgb * w, w);
        }
    }
    return sum.a > 0.0 ? vec4(sum.rgb / sum.a, sum.a / (foot.x * foot.y)) : vec4(0.0);
}`;

/** The vertex attribute holding each quad's {@link SPRITE_SAMPLE_GLSL} `rect`, four floats a vertex. */
export const SPRITE_RECT = "spriteRect";

/**
 * Patches a built-in three material whose map is a sprite atlas to draw its map through {@link SPRITE_SAMPLE_GLSL},
 * the sprite's box coming from the geometry's {@link SPRITE_RECT} attribute. Keeps any patch the material has.
 */
export function filteredSprite<M extends THREE.Material>(material: M): M {
    const before = material.onBeforeCompile.bind(material);
    const key = material.customProgramCacheKey();
    material.onBeforeCompile = (shader, renderer) => {
        before(shader, renderer);
        shader.vertexShader =
            `attribute vec4 ${SPRITE_RECT};\nflat varying vec4 vSpriteRect;\n` +
            shader.vertexShader.replace("#include <uv_vertex>", `#include <uv_vertex>\nvSpriteRect = ${SPRITE_RECT};`);
        shader.fragmentShader = shader.fragmentShader
            .replace(
                "void main() {",
                "flat varying vec4 vSpriteRect;\n#ifdef USE_MAP\n" +
                    "vec4 spriteTexel(ivec2 texel) { return texelFetch(map, texel, 0); }\n" +
                    SPRITE_SAMPLE_GLSL +
                    "\n#endif\nvoid main() {",
            )
            .replace(
                "#include <map_fragment>",
                "#ifdef USE_MAP\ndiffuseColor *= spriteSample(map, vMapUv, vSpriteRect);\n#endif",
            );
    };
    material.customProgramCacheKey = () => `${key}+spriteFilter`;
    return material;
}

/** Writes `u0 v0 u1 v1` as the {@link SPRITE_RECT} of the four vertices of quad `q`. */
export function writeSpriteRect(rect: Float32Array, q: number, u0: number, v0: number, u1: number, v1: number) {
    for (let k = 0; k < 4; k++) {
        const o = (q * 4 + k) * 4;
        rect[o] = u0;
        rect[o + 1] = v0;
        rect[o + 2] = u1;
        rect[o + 3] = v1;
    }
}
