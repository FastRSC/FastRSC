import * as THREE from "three";
import type {PlayerLayerAtlas} from "./playerLayerAtlas";

const textures = new WeakMap<PlayerLayerAtlas, THREE.Texture>();

/** The atlas as a texture, made once per atlas: its alpha byte is a tag and its RGB a shade ramp, so neither converted. */
export function playerLayerTexture(atlas: PlayerLayerAtlas): THREE.Texture {
    let tex = textures.get(atlas);
    if (tex) return tex;
    tex = new THREE.Texture(atlas.image);
    tex.magFilter = THREE.NearestFilter;
    tex.minFilter = THREE.NearestFilter;
    tex.generateMipmaps = false;
    tex.flipY = false;
    tex.premultiplyAlpha = false;
    tex.colorSpace = THREE.NoColorSpace;
    tex.needsUpdate = true;
    textures.set(atlas, tex);
    return tex;
}
