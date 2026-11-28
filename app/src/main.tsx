import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { ConfirmHost } from "./components/Confirm";
import { ContextMenuProvider } from "./components/ContextMenu";
import { TooltipProvider } from "./components/Tooltip";
import "./styles.css";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <ContextMenuProvider>
      <App />
      <TooltipProvider />
      <ConfirmHost />
    </ContextMenuProvider>
  </React.StrictMode>,
);
