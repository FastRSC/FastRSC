import * as THREE from "three";

/**
 * NDC depth of `p` under `viewProj`, from {@link spriteViewProj} for the coming frame. Every quad of
 * one sprite carries this one value as its `depth` attribute, so coplanar layers and sprites on one
 * tile tie exactly and draw order settles them, as rsc-c's scene_add_sprite gives each sprite one depth.
 */
export function anchorDepth(viewProj: THREE.Matrix4, p: THREE.Vector3): number {
    const e = viewProj.elements;
    const z = e[2] * p.x + e[6] * p.y + e[10] * p.z + e[14];
    const w = e[3] * p.x + e[7] * p.y + e[11] * p.z + e[15];
    return z / w;
}

/**
 * The view-projection matrix the next render will use, written into `out`. Needed because the
 * camera sits outside the scene graph, so three refreshes its inverse only inside `render`.
 */
export function spriteViewProj(camera: THREE.Camera, out: THREE.Matrix4): THREE.Matrix4 {
    camera.updateMatrixWorld();
    return out.copy(camera.matrixWorld).invert().premultiply(camera.projectionMatrix);
}

/**
 * Vertex-shader statement that replaces the projected z with the `depth` attribute, shifted by `depthShift`: how far,
 * in NDC, the view's depths have moved since the attribute was written. A pan of an orthographic camera moves every
 * point's depth by the same amount, so sprites placed before it stay right.
 */
export const DEPTH_FROM_ANCHOR = "gl_Position.z = (depth + depthShift) * gl_Position.w;";

/** Patches a built-in three material to draw at its `depth` attribute, shifted by `depthShift` ({@link DEPTH_FROM_ANCHOR}). */
export function atAnchorDepth<M extends THREE.Material>(material: M, depthShift: THREE.IUniform<number>): M {
    material.onBeforeCompile = (shader) => {
        shader.uniforms.depthShift = depthShift;
        shader.vertexShader =
            "attribute float depth;\nuniform float depthShift;\n" +
            shader.vertexShader.replace("#include <project_vertex>", `#include <project_vertex>\n${DEPTH_FROM_ANCHOR}`);
    };
    material.customProgramCacheKey = () => "anchorDepth";
    return material;
}

/** The stencil value a standing figure's pixels carry, which a ceiling drawn after them leaves uncovered. */
export const FIGURE_STENCIL = 1;

/**
 * Marks `material`'s drawn pixels with {@link FIGURE_STENCIL}. A figure is taller than a storey and drawn at its feet's
 * depth, so the ceiling over its room would otherwise cut off its head.
 */
export function marksFigure<M extends THREE.Material>(material: M): M {
    material.stencilWrite = true;
    material.stencilRef = FIGURE_STENCIL;
    material.stencilFunc = THREE.AlwaysStencilFunc;
    material.stencilZPass = THREE.ReplaceStencilOp;
    return material;
}

/**
 * Sideways shift of a fighter's sprite, in engine units: the client moves it `width * scale / 100`
 * pixels, where `scale` is 256 engine units projected.
 *
 * @see https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/mudclient.java#L6660 mudclient.drawPlayer
 * @see https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/mudclient.java#L6408 mudclient.drawNPC
 * @see https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/graphics/three/Scene.java#L2739 Scene.endScene
 */
export function combatShift(width: number): number {
    return (width * 256) / 100;
}
