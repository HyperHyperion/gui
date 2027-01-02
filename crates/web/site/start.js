// SPDX-License-Identifier: AGPL-3.0-only

// Loads the program and starts its screens in the canvas.

const notice = document.getElementById("notice");

try {
  const { default: load, start } = await import("./gui_web.js");
  await load();
  await start(document.getElementById("screen"));
  notice.hidden = true;
} catch (error) {
  console.error(error);
  notice.textContent =
    "The Support Element cannot start. It needs a browser with WebAssembly and WebGL. " +
    `The browser gives this reason: ${error?.message ?? error}`;
}
