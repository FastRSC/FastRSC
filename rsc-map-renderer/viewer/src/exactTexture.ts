import * as THREE from "three";

/**
 * A baked sprite sheet as a texture of its exact texels, nearest-filtered and not flipped, decoded off the page's
 * thread: an image element would be decoded on it, by the upload. Its pixels are freed once uploaded, so it uploads
 * once. Rejects when the file cannot be fetched or decoded.
 */
export async function loadSpriteSheet(url: string): Promise<THREE.Texture> {
    const res = await fetch(url);
    if (!res.ok) throw new Error(`${url} → ${res.status}`);
    // As three uploads an sRGB image: neither premultiplied nor converted.
    const bitmap = await createImageBitmap(await res.blob(), {
        premultiplyAlpha: "none",
        colorSpaceConversion: "none",
    });
    const tex = new THREE.Texture(bitmap);
    tex.magFilter = THREE.NearestFilter;
    tex.minFilter = THREE.NearestFilter;
    tex.flipY = false;
    // Marked sRGB so three's decode and output encode cancel and the baked colours come through exact.
    tex.colorSpace = THREE.SRGBColorSpace;
    // Uploaded once, the decoded copy would only hold memory: a lost context is never restored here.
    tex.onUpdate = () => bitmap.close();
    tex.needsUpdate = true;
    return tex;
}
