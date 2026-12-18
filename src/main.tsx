import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./styles.css";

// WebKitGTK 2.30 (UOS 20) ignores `gap` on flex containers. Detect it once and let
// styles.css apply margin-based fallbacks through the `no-flex-gap` root class.
function detectFlexGapSupport(): boolean {
  const probe = document.createElement("div");
  probe.style.cssText = "position:absolute;visibility:hidden;display:flex;flex-direction:column;row-gap:1px";
  probe.appendChild(document.createElement("div"));
  document.body.appendChild(probe);
  const supported = probe.scrollHeight === 1;
  probe.remove();
  return supported;
}
if (!detectFlexGapSupport()) {
  document.documentElement.classList.add("no-flex-gap");
}

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode><App /></React.StrictMode>,
);
