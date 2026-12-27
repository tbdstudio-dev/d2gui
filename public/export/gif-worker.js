// gifenc 1.0.3 (MIT), vendored alongside this worker for offline use.
import { GIFEncoder, quantize, applyPalette } from "./gifenc.js";

const gif = GIFEncoder();
const palettes = new Map();
self.onmessage = ({data: {pixels, width, height, delay, last, paletteKey = 0}}) => {
  let palette = palettes.get(paletteKey);
  if (!palette) {
    palette = quantize(pixels, 256);
    palettes.set(paletteKey, palette);
  }
  const indices = applyPalette(pixels, palette);
  gif.writeFrame(indices, width, height, {palette, delay, repeat: 0});
  if (last) {
    gif.finish();
    const bytes = gif.bytes();
    self.postMessage(bytes, [bytes.buffer]);
  } else {
    self.postMessage(null);
  }
};
