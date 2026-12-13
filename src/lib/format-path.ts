let context: CanvasRenderingContext2D | null | undefined;
let measuredFont = "";
const characterWidths = new Map<string, number>();

function getContext(font: string): CanvasRenderingContext2D | null {
  if (context === undefined) context = document.createElement("canvas").getContext("2d");
  if (context && font !== measuredFont) {
    context.font = font;
    measuredFont = font;
    characterWidths.clear();
  }
  return context;
}

export interface FormattedPath {
  directory: string;
  filename: string;
  truncated: boolean;
}

/** Preserve the final path component on one line when it fits. */
export function formatSingleLinePath(path: string, width: number, font: string): string {
  if (width <= 0 || !font) return path;
  const ctx = getContext(font);
  if (!ctx || ctx.measureText(path).width <= width) return path;
  const chars = Array.from(path);
  const end = /[\\/]$/.test(path) ? path.length - 1 : path.length;
  const separator = Math.max(path.lastIndexOf("\\", end - 1), path.lastIndexOf("/", end - 1));
  if (separator >= 0) {
    const prefix = Array.from(path.slice(0, separator));
    const suffix = path.slice(separator);
    const minimum = Math.min(3, prefix.length);
    const candidate = (length: number) => prefix.slice(0, length).join("") + "…" + suffix;
    if (ctx.measureText(candidate(minimum)).width <= width) {
      let low = minimum;
      let high = prefix.length;
      while (low < high) {
        const middle = Math.ceil((low + high) / 2);
        if (ctx.measureText(candidate(middle)).width <= width) low = middle;
        else high = middle - 1;
      }
      return candidate(low);
    }
  }
  let low = 0;
  let high = chars.length;
  const candidate = (length: number) => {
    const first = Math.ceil(length / 2);
    const last = length - first;
    return chars.slice(0, first).join("") + "…" + (last ? chars.slice(-last).join("") : "");
  };
  while (low < high) {
    const middle = Math.ceil((low + high) / 2);
    if (ctx.measureText(candidate(middle)).width <= width) low = middle;
    else high = middle - 1;
  }
  return candidate(low);
}

/** Prefer the complete filename; fall back to truncating the whole path in the middle. */
export function formatPath(path: string, width: number, font: string): FormattedPath {
  const pathEnd = /[\\/]$/.test(path) ? path.length - 1 : path.length;
  const separator = Math.max(path.lastIndexOf("\\", pathEnd - 1), path.lastIndexOf("/", pathEnd - 1));
  const directory = path.slice(0, separator + 1);
  const filename = path.slice(separator + 1);
  const full = { directory, filename, truncated: false };
  if (width <= 0 || !font) return full;
  const ctx = getContext(font);
  if (!ctx) return full;
  const characters = Array.from(path);
  const directoryChars = Array.from(directory);
  const filenameChars = Array.from(filename);
  function fits(value: string[]): boolean {
    let lineWidth = 0;
    let lines = 1;
    for (const character of value) {
      let size = characterWidths.get(character);
      if (size === undefined) {
        size = ctx!.measureText(character).width;
        characterWidths.set(character, size);
      }
      if (lineWidth + size > width && lineWidth > 0) {
        if (++lines > 2) return false;
        lineWidth = 0;
      }
      lineWidth += size;
    }
    return true;
  }
  if (fits(characters)) return full;

  if (directoryChars.length) {
    const lastSeparator = directoryChars[directoryChars.length - 1];
    const maxPrefix = directoryChars.length - 1;
    const minPrefix = Math.min(3, maxPrefix);
    const candidate = (length: number) => [...directoryChars.slice(0, length), "…", lastSeparator, ...filenameChars];
    if (fits(candidate(minPrefix))) {
      let low = minPrefix;
      let high = maxPrefix;
      while (low < high) {
        const middle = Math.ceil((low + high) / 2);
        if (fits(candidate(middle))) low = middle;
        else high = middle - 1;
      }
      return { directory: directoryChars.slice(0, low).join("") + "…" + lastSeparator, filename, truncated: true };
    }
  }

  let low = 0;
  let high = characters.length - 1;
  while (low < high) {
    const count = Math.ceil((low + high) / 2);
    const start = Math.ceil(count * 0.45);
    const end = count - start;
    const candidate = [...characters.slice(0, start), "…", ...characters.slice(characters.length - end)];
    if (fits(candidate)) low = count;
    else high = count - 1;
  }
  const start = Math.ceil(low * 0.45);
  const end = low - start;
  const suffixStart = characters.length - end;
  const prefix = characters.slice(0, start);
  const suffix = characters.slice(suffixStart);
  const dirLength = directoryChars.length;
  if (suffixStart >= dirLength) {
    return {
      directory: prefix.slice(0, dirLength).join(""),
      filename: prefix.slice(dirLength).join("") + "…" + suffix.join(""),
      truncated: true,
    };
  }
  return {
    directory: prefix.join("") + "…" + characters.slice(suffixStart, dirLength).join(""),
    filename,
    truncated: true,
  };
}
