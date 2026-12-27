function chooseExportOptions(format, width, height, {defaultSeconds = 3, boardFrameCount = 0} = {}) {
  const dialog = document.getElementById("export-dialog");
  const form = dialog.querySelector("form");
  const fields = form.elements;
  const presets = form.querySelectorAll("[data-scale]");
  const hint = form.querySelector("small");
  form.reset();
  if (format === "GIF") fields.seconds.value = defaultSeconds;
  dialog.returnValue = "";
  form.querySelector("h2").textContent = "匯出 " + format;
  const animated = format === "GIF";
  const showGifTiming = animated && !boardFrameCount;
  document.getElementById("gif-settings").hidden = !showGifTiming;
  fields.seconds.disabled = !showGifTiming;
  fields.transparent.checked = !animated && format !== "JPG";
  fields.transparent.parentElement.hidden = !fields.transparent.checked;
  fields.quality.parentElement.hidden = animated || format === "PNG";
  const pixels = n => Math.max(1, Math.round(n));
  const fits = (w, h) => w <= 8192 && h <= 8192 && w * h <= 16777216;
  const frameCount = () => boardFrameCount || Number(fields.fps.value) * fields.seconds.valueAsNumber;
  const pixelLimit = () => animated ? Math.min(16777216, 200_000_000 / frameCount()) : 16777216;
  function refresh() {
    const w = fields.width.valueAsNumber;
    const h = fields.height.valueAsNumber;
    for (const button of presets) {
      const k = Number(button.dataset.scale);
      const x = pixels(width * k), y = pixels(height * k);
      button.disabled = !fits(x, y) || x * y > pixelLimit();
      button.setAttribute("aria-pressed", w === x && h === y);
    }
    const tooLarge = animated && w * h > pixelLimit();
    fields.save.disabled = !form.checkValidity() || !fits(w, h) || tooLarge;
    hint.classList.toggle("invalid", fields.save.disabled);
    hint.textContent = tooLarge ? "動畫過大，請降低尺寸、幀率或秒數。"
      : animated && !fields.seconds.validity.valid ? "請輸入 1 到 30 的整數秒數。"
      : fields.save.disabled
      ? "請輸入正整數，每邊最多 8192 px，總像素最多 16,777,216。"
      : "原始尺寸 " + pixels(width) + " × " + pixels(height) + " px";
    form.querySelector("output").value = fields.quality.value + "%";
  }
  function setScale(k) {
    fields.width.value = pixels(width * k);
    fields.height.value = pixels(height * k);
    refresh();
  }
  for (const button of presets) button.onclick = () => setScale(Number(button.dataset.scale));
  let last = fields.width;
  form.oninput = ({target}) => {
    if (target === fields.width || target === fields.height) last = target;
    if (fields.locked.checked && (target === last || target === fields.locked) && last.validity.valid) {
      if (last === fields.width) fields.height.value = pixels(last.valueAsNumber * height / width);
      else fields.width.value = pixels(last.valueAsNumber * width / height);
    }
    refresh();
  };
  setScale(2);
  if (fields.save.disabled) setScale(1);
  if (fields.save.disabled) {
    const k = Math.min(8192 / Math.max(width, height), Math.sqrt(pixelLimit() / (width * height)));
    fields.width.value = Math.max(1, Math.floor(width * k));
    fields.height.value = Math.max(1, Math.floor(height * k));
    refresh();
  }
  fields.cancel.onclick = () => dialog.close();
  form.onsubmit = event => {
    event.preventDefault();
    if (!fields.save.disabled) dialog.close("save");
  };
  dialog.showModal();
  return new Promise(resolve => {
    dialog.onclose = () => resolve(dialog.returnValue === "save" ? {
      width: fields.width.valueAsNumber,
      height: fields.height.valueAsNumber,
      transparent: fields.transparent.checked,
      fps: Number(fields.fps.value),
      seconds: fields.seconds.valueAsNumber,
      quality: fields.quality.valueAsNumber / 100,
    } : null);
  });
}

async function rasterizeDiagram(svg, format) {
  const mime = {PNG: "image/png", JPG: "image/jpeg", WebP: "image/webp"}[format];
  const doc = new DOMParser().parseFromString(svg, "image/svg+xml");
  const root = doc.documentElement;
  if (root.localName !== "svg") throw new Error("無效的 SVG");
  const box = root.viewBox.baseVal;
  const width = box.width || root.width.baseVal.value;
  const height = box.height || root.height.baseVal.value;
  if (!(width > 0 && height > 0)) throw new Error("無效的圖表尺寸");
  const paths = [...root.querySelectorAll(".animated-connection, [style*='dashdraw']")];
  const boards = [...root.querySelectorAll("g[style*='d2Transition']")];
  if (format === "GIF" && !paths.length && boards.length < 2) {
    throw new Error("找不到動畫元素。請先在連線上設定 style.animated: true，或建立 Steps / Scenarios / Layers。");
  }
  let cycleMs = 0;
  let defaultSeconds = 3;
  if (boards.length >= 2) {
    const dur = boards[0].style.animationDuration || "";
    const ms = parseFloat(dur) * (dur.endsWith("ms") ? 1 : 1000);
    cycleMs = ms > 0 ? ms : boards.length * 1200;
    defaultSeconds = Math.min(30, Math.max(1, Math.ceil(cycleMs / 1000)));
  }
  const boardFrameCount = format === "GIF" && !paths.length && boards.length >= 2 ? boards.length : 0;
  const options = await chooseExportOptions(format, width, height, {defaultSeconds, boardFrameCount});
  if (!options) return null;
  if (options.transparent) {
    // D2 places its background directly under the diagram, outside shape groups.
    const diagram = doc.querySelector("svg.d2-svg");
    const background = diagram?.querySelector(":scope > rect");
    if (background) {
      const bounds = diagram.viewBox.baseVal;
      const covers = (length, size) => length.valueAsString === "100%" || length.value >= size;
      if (covers(background.width.baseVal, bounds.width || width) &&
          covers(background.height.baseVal, bounds.height || height)) {
        background.style.setProperty("fill", "none", "important");
      }
    }
  }

  // SVG loaded as an image cannot fetch external icons.
  await Promise.all([...doc.querySelectorAll("image")].map(async icon => {
    const href = icon.href.baseVal;
    if (!href || /^(data:|#)/i.test(href)) return;
    const response = await fetch(href, {credentials: "omit"});
    if (!response.ok) throw new Error("無法載入圖示 " + href);
    const blob = await response.blob();
    const reader = new FileReader();
    const data = await new Promise((resolve, reject) => {
      reader.onload = () => resolve(reader.result);
      reader.onerror = () => reject(reader.error);
      reader.readAsDataURL(blob);
    });
    icon.setAttribute("href", data);
    icon.removeAttributeNS("http://www.w3.org/1999/xlink", "href");
  }));

  const canvas = document.createElement("canvas");
  canvas.width = options.width;
  canvas.height = options.height;
  if (!root.hasAttribute("viewBox")) root.setAttribute("viewBox", "0 0 " + width + " " + height);
  root.setAttribute("preserveAspectRatio", "none");
  root.setAttribute("width", canvas.width);
  root.setAttribute("height", canvas.height);
  const ctx = canvas.getContext("2d", {willReadFrequently: format === "GIF"});
  async function draw() {
    const source = new XMLSerializer().serializeToString(root);
    const url = URL.createObjectURL(new Blob([source], {type: "image/svg+xml"}));
    try {
      const image = new Image();
      image.src = url;
      await image.decode();
      if (!options.transparent) {
        ctx.fillStyle = "white";
        ctx.fillRect(0, 0, canvas.width, canvas.height);
      }
      ctx.drawImage(image, 0, 0, canvas.width, canvas.height);
    } finally {
      URL.revokeObjectURL(url);
    }
  }
  if (format === "GIF") return encodeGif(paths, boards, cycleMs, options, draw, ctx);
  await draw();
  const result = await new Promise(resolve => canvas.toBlob(resolve, mime, options.quality));
  if (result?.type !== mime) throw new Error("瀏覽器無法編碼 " + mime);
  return result;
}

async function encodeGif(paths, boards, cycleMs, {width, height, fps, seconds}, draw, ctx) {
  const dialog = document.getElementById("export-progress");
  const progress = dialog.querySelector("progress");
  const label = dialog.querySelector("output");
  const boardOnly = !paths.length && boards.length >= 2;
  const count = boardOnly ? boards.length : fps * seconds;
  const worker = new Worker(new URL("./gif-worker.js", import.meta.url), {type: "module"});
  const failure = new Promise((_, reject) => {
    worker.onerror = e => reject(new Error(e.message || "GIF 編碼器載入失敗"));
  });
  const cancelled = new Promise(resolve => { dialog.onclose = () => resolve(null); });
  progress.max = count;
  progress.value = 0;
  dialog.showModal();
  let boardAnchor = null;
  if (boards.length >= 2) {
    const shared = boards[0].ownerDocument.createElementNS(boards[0].namespaceURI, "defs");
    for (const board of boards) {
      for (const def of board.querySelectorAll("marker[id]")) {
        shared.append(def);
      }
      board.style.removeProperty("animation");
      board.style.setProperty("opacity", "1", "important");
    }
    if (shared.childElementCount) boards[0].before(shared);
    boardAnchor = boards[0].ownerDocument.createComment("board");
    boards[0].before(boardAnchor);
    for (const board of boards) board.remove();
  }
  // Freeze D2's CSS dashdraw animation and swap the active board deterministically.
  const ticks = i => Math.round(i * 100 / fps); // GIF stores centiseconds.
  const stepMs = boards.length >= 2 ? cycleMs / boards.length : 0;
  const boardDelay = Math.max(10, Math.round(stepMs / 10) * 10);
  async function render() {
    let mounted = null;
    for (let i = 0; i < count; i++) {
      label.textContent = "匯出 GIF · " + (i + 1) + " / " + count;
      let paletteKey = 0;
      if (boards.length >= 2) {
        const active = boardOnly
          ? i
          : Math.floor((((i / fps) * 1000) % cycleMs) / stepMs) % boards.length;
        paletteKey = active;
        const next = boards[active];
        if (mounted !== next) {
          mounted?.remove();
          boardAnchor.before(next);
          mounted = next;
        }
      }
      for (const path of paths) {
        path.style.setProperty("animation-play-state", "paused", "important");
        path.style.setProperty("animation-delay", (-i / fps) + "s", "important");
      }
      await draw();
      if (!dialog.open) return null;
      const pixels = ctx.getImageData(0, 0, width, height).data;
      const delay = boardOnly ? boardDelay : 10 * (ticks(i + 1) - ticks(i));
      // Wait for acknowledgement before allocating another frame.
      const bytes = await new Promise(resolve => {
        worker.onmessage = e => resolve(e.data);
        worker.postMessage({pixels, width, height, delay, paletteKey, last: i === count - 1}, [pixels.buffer]);
      });
      progress.value = i + 1;
      if (bytes) return new Blob([bytes], {type: "image/gif"});
    }
  }
  try {
    return await Promise.race([render(), failure, cancelled]);
  } finally {
    worker.terminate();
    dialog.close();
  }
}

window.exportD2Diagram = async (svg, format) => {
  try {
    const ext = format.toLowerCase();
    const file = ext === "svg"
      ? new Blob([svg], {type: "image/svg+xml"})
      : await rasterizeDiagram(svg, format);
    if (!file) return;
    const link = document.createElement("a");
    link.href = URL.createObjectURL(file);
    link.download = "diagram." + ext;
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 30000);
  } catch (error) {
    alert(format + " 匯出失敗：" + error.message);
  }
};
