/**
 * The height of what the screen shows, in CSS pixels: the visual viewport's where the browser has one, else the root
 * element's client height. Unlike `innerHeight` or a `vh` unit, it never counts what a mobile browser's toolbar
 * covers.
 */
export function viewportHeight(): number {
    return window.visualViewport?.height ?? document.documentElement.clientHeight;
}
