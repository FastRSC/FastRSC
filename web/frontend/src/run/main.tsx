import {createRoot} from "react-dom/client";
import "@world3d/ui/tokens.css";
import "../font.css";
import {BotsLab} from "../lab/bots/BotsLab";
import {servedFolder} from "../lab/bots/folder";

// The page `fastrsc run` serves: the lab on the folder it was started in.
const folder = servedFolder();
const rootElement = document.getElementById("root");
if (!rootElement) throw new Error("root element missing from index.html");
createRoot(rootElement).render(<BotsLab folder={folder} />);
