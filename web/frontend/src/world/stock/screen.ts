// What the GUI's panels and screens are drawn with each frame (gui.ts draws them; each keeps its own state).
import type {StockAssets} from "./assets.ts";
import type {Command, GuiModel} from "./model.ts";
import type {Pointer} from "./panel.ts";
import type {Surface} from "./surface.ts";

export interface GuiHost {
    /** The site's numbers (1,063), for what the GUI adds. */
    num(n: number): string;
    /** What a chosen entry would send; nothing is sent until control exists (§13.6). */
    command(c: Command): void;
}

/** One frame's input and outputs, as the client's mudclient fields hold them. */
export interface Frame {
    s: Surface;
    a: StockAssets;
    model: GuiModel;
    host: GuiHost;
    /** mouseX, mouseY and the button held. */
    pointer: Pointer;
    /** mouseButtonClick this frame: 0 none, 1 the left, 2 the right. Set it to 0 once a click is used. */
    click: number;
    /**
     * A right-click menu entry for what is under the pointer (the client's menuCommon.addCharacterItem…); `command` null
     * for one whose action sends nothing.
     */
    menu(label: string, actor: string, priority: number, command: Command | null): void;
}
