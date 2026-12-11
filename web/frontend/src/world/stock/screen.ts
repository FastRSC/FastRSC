// What the GUI's panels and screens are drawn with each frame (gui.ts draws them; each keeps its own state).
import type {StockAssets} from "./assets.ts";
import type {ChatTab} from "./chatBox.ts";
import type {Command, GuiModel} from "./model.ts";
import type {Pointer} from "./panel.ts";
import type {Surface} from "./surface.ts";

export interface GuiHost {
    /** The site's numbers (1,063), for what the GUI adds. */
    num(n: number): string;
    /** What a chosen entry sends: to the server while the page plays, nowhere while it watches (§13.6). */
    command(c: Command): void;
    /** A chat box tab chosen while the page plays. */
    chatTab?(tab: ChatTab): void;
    /** A page the chat line opens (`::wiki`). */
    openUrl?(url: string): void;
    /**
     * While the page plays the character: the world's entries for what is under the pointer, as drawUiTab0 adds them
     * (orsc/mudclient.java:7749-8130); `touch` for the Android client's.
     */
    world?(
        add: (label: string, actor: string, priority: number, command: Command | null) => void,
        touch: boolean,
    ): void;
}

/** What the client does to its own GUI as it handles a command: the tab it opens or closes, the click cross it starts. */
export interface GuiEffect {
    /** The tab shown after it, 0 for none. */
    tab?: number;
    /** A walk was sent: the cross at the click, red for an action's, yellow for Walk here (:5384-5424, :13671). */
    cross?: "red" | "yellow";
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
