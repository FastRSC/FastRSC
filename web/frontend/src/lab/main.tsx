import {createRoot} from "react-dom/client";
import "@world3d/ui/tokens.css";
import "../font.css";
import {BotsLab} from "./bots/BotsLab";

// The lab's pages: /lab/bots, the bot program builder's demo, which needs no backend.
const rootElement = document.getElementById("root");
if (!rootElement) throw new Error("root element missing from index.html");
createRoot(rootElement).render(
    location.pathname.replace(/\/$/, "") === "/lab/bots" ? <BotsLab /> : <p className="bl-none">Not found</p>,
);
