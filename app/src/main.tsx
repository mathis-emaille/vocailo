import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { ConfirmHost } from "./components/Confirm";
import { ContextMenuProvider } from "./components/ContextMenu";
import { TooltipProvider } from "./components/Tooltip";
import "./styles.css";

import DictationOverlay from "./views/DictationOverlay";

const root = ReactDOM.createRoot(document.getElementById("root") as HTMLElement);

// The `dictation` window only shows the floating pill on a transparent background.
if (location.hash === "#dictation") {
  document.documentElement.classList.add("overlay");
  document.getElementById("splash")?.remove();
  root.render(<DictationOverlay />);
} else root.render(
  <React.StrictMode>
    <ContextMenuProvider>
      <App />
      <TooltipProvider />
      <ConfirmHost />
    </ContextMenuProvider>
  </React.StrictMode>,
);
