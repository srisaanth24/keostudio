import { createRoot } from "react-dom/client";
import { App } from "./App";
import { Guard } from "./Guard";
import { calm, freeKeys } from "./gestures";
import "./style.css";
calm(); freeKeys();
createRoot(document.getElementById("root")!).render(<Guard><App /></Guard>);
