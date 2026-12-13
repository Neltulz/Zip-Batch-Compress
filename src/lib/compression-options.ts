export const compressionLevels = ["Store", "Fastest", "Fast", "Normal", "Max", "Ultra"] as const;
export const archiveFormats = ["7z", "zip"] as const;
export type ArchiveFormat = typeof archiveFormats[number];
export const compressionMethods = ["Automatic", "LZMA2", "LZMA", "PPMd", "BZip2", "Deflate", "Deflate64"] as const;
export const methodsByFormat: Record<ArchiveFormat, readonly string[]> = {
  "7z": ["Automatic", "LZMA2", "LZMA", "PPMd", "BZip2", "Deflate"],
  zip: ["Automatic", "Deflate", "Deflate64", "BZip2", "LZMA", "PPMd"],
};

export function isArchiveFormat(value: unknown): value is ArchiveFormat {
  return typeof value === "string" && (archiveFormats as readonly string[]).includes(value);
}

export function resolvedMethod(format: ArchiveFormat, level: string, method: string): string {
  if (level === "Store") return "None";
  return method === "Automatic" ? (format === "7z" ? "LZMA2 (Auto)" : "Deflate (Auto)") : method;
}
export const dictionarySizes = ["Automatic", "1 MB", "4 MB", "16 MB", "32 MB", "64 MB", "128 MB", "256 MB"] as const;
export const wordSizes = ["Automatic", "16", "32", "64", "128", "273"] as const;
export const ppmdMemorySizes = ["Automatic", "16 MB", "32 MB", "64 MB", "128 MB", "256 MB"] as const;
export const ppmdOrders = ["Automatic", "4", "6", "8", "12", "16"] as const;
export const solidModes = ["Automatic", "Non-solid", "Solid"] as const;
export const threadCounts = ["Automatic", "1", "2", "4", "8", "16"] as const;

export interface CompressionOptions {
  method: string;
  dictionarySize: string;
  wordSize: string;
  ppmdMemory: string;
  ppmdOrder: string;
  solidMode: string;
  threads: string;
}

export function defaultCompressionOptions(): CompressionOptions {
  return { method: "Automatic", dictionarySize: "Automatic", wordSize: "Automatic", ppmdMemory: "Automatic", ppmdOrder: "Automatic", solidMode: "Automatic", threads: "Automatic" };
}

export function validCompressionOptions(value: unknown): value is CompressionOptions {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return false;
  const record = value as Record<string, unknown>;
  const allowed: Record<keyof CompressionOptions, readonly string[]> = {
    method: compressionMethods, dictionarySize: dictionarySizes, wordSize: wordSizes,
    ppmdMemory: ppmdMemorySizes, ppmdOrder: ppmdOrders, solidMode: solidModes, threads: threadCounts,
  };
  return Object.keys(record).length === Object.keys(allowed).length &&
    (Object.keys(allowed) as (keyof CompressionOptions)[]).every((key) => typeof record[key] === "string" && allowed[key].includes(record[key] as string));
}

/** Store only settings that apply to the chosen method. */
export function effectiveCompressionOptions(level: string, options: CompressionOptions, format: ArchiveFormat = "7z"): CompressionOptions {
  if (level === "Store") return defaultCompressionOptions();
  const lzma = (options.method === "Automatic" && format === "7z") || options.method === "LZMA" || options.method === "LZMA2";
  const ppmd = options.method === "PPMd";
  return {
    ...options,
    dictionarySize: lzma ? options.dictionarySize : "Automatic",
    wordSize: lzma ? options.wordSize : "Automatic",
    ppmdMemory: ppmd ? options.ppmdMemory : "Automatic",
    ppmdOrder: ppmd ? options.ppmdOrder : "Automatic",
    solidMode: format === "7z" ? options.solidMode : "Automatic",
    threads: ppmd || (options.method === "LZMA" && !["Automatic", "1", "2"].includes(options.threads)) ? "Automatic" : options.threads,
  };
}
