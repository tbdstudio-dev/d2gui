// gifenc 1.0.3 (MIT), vendored alongside this worker for offline use.
import { GIFEncoder, quantize, applyPalette } from "./gifenc.js";

const gif = GIFEncoder();
self.onmessage = ({data: {pixels, width, height, delay, last}}) => {
  const palette = quantize(pixels, 256);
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
