import {createRoot} from "react-dom/client";
import {adoptHostBakeRoot} from "../api";
import App from "./App";
import "leaflet/dist/leaflet.css";
import "../livemap-page.css";
import "../livemap.css";

const rootElement = document.getElementById("root");
if (!rootElement) throw new Error("root element missing from index.html");

const root = createRoot(rootElement);
// The map's assets are the bake's, under its root, once the host has one.
void adoptHostBakeRoot().then(() => root.render(<App />));
