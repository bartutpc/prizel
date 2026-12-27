import type { EngineId, HostPlatform } from "./tauri";

export const PLATFORM_ORDER: HostPlatform[] = [
  "linux_arch",
  "linux_debian",
  "linux_fedora",
  "linux_suse",
  "windows",
  "macos",
  "linux_other",
];

type ExternalEngineId = Exclude<EngineId, "native_rust">;

const ARCH_PACKAGES: Record<ExternalEngineId, string> = {
  libre_office: "libreoffice-fresh",
  pandoc: "pandoc-cli",
  pdf_to_text: "poppler",
  pdf_to_ppm: "poppler",
  ffmpeg: "ffmpeg",
  ffprobe: "ffmpeg",
  rsvg_convert: "librsvg",
  heif_convert: "libheif",
  avif_dec: "libavif",
  avif_enc: "libavif",
  unrar: "unrar",
};

const DEBIAN_PACKAGES: Record<ExternalEngineId, string> = {
  libre_office: "libreoffice",
  pandoc: "pandoc",
  pdf_to_text: "poppler-utils",
  pdf_to_ppm: "poppler-utils",
  ffmpeg: "ffmpeg",
  ffprobe: "ffmpeg",
  rsvg_convert: "librsvg2-bin",
  heif_convert: "libheif-examples",
  avif_dec: "libavif-bin",
  avif_enc: "libavif-bin",
  unrar: "unrar",
};

const FEDORA_PACKAGES: Record<ExternalEngineId, string> = {
  libre_office: "libreoffice",
  pandoc: "pandoc",
  pdf_to_text: "poppler-utils",
  pdf_to_ppm: "poppler-utils",
  ffmpeg: "ffmpeg",
  ffprobe: "ffmpeg",
  rsvg_convert: "librsvg2-tools",
  heif_convert: "libheif-tools",
  avif_dec: "libavif-tools",
  avif_enc: "libavif-tools",
  unrar: "unrar",
};

const SUSE_PACKAGES: Record<ExternalEngineId, string> = {
  libre_office: "libreoffice",
  pandoc: "pandoc",
  pdf_to_text: "poppler-tools",
  pdf_to_ppm: "poppler-tools",
  ffmpeg: "ffmpeg",
  ffprobe: "ffmpeg",
  rsvg_convert: "rsvg-convert",
  heif_convert: "libheif-tools",
  avif_dec: "libavif-tools",
  avif_enc: "libavif-tools",
  unrar: "unrar",
};

const LINUX_OTHER_PACKAGES: Record<ExternalEngineId, string> = {
  libre_office: "libreoffice",
  pandoc: "pandoc",
  pdf_to_text: "poppler",
  pdf_to_ppm: "poppler",
  ffmpeg: "ffmpeg",
  ffprobe: "ffmpeg",
  rsvg_convert: "librsvg",
  heif_convert: "libheif",
  avif_dec: "libavif",
  avif_enc: "libavif",
  unrar: "unrar",
};

const MACOS_COMMANDS: Record<ExternalEngineId, { kind: "cask" | "formula"; pkg: string }> = {
  libre_office: { kind: "cask", pkg: "libreoffice" },
  pandoc: { kind: "formula", pkg: "pandoc" },
  pdf_to_text: { kind: "formula", pkg: "poppler" },
  pdf_to_ppm: { kind: "formula", pkg: "poppler" },
  ffmpeg: { kind: "formula", pkg: "ffmpeg" },
  ffprobe: { kind: "formula", pkg: "ffmpeg" },
  rsvg_convert: { kind: "formula", pkg: "librsvg" },
  heif_convert: { kind: "formula", pkg: "libheif" },
  avif_dec: { kind: "formula", pkg: "libavif" },
  avif_enc: { kind: "formula", pkg: "libavif" },
  unrar: { kind: "formula", pkg: "rar" },
};

const WINDOWS_COMMANDS: Record<ExternalEngineId, { manager: "winget" | "scoop"; pkg: string }> = {
  libre_office: { manager: "winget", pkg: "TheDocumentFoundation.LibreOffice" },
  pandoc: { manager: "winget", pkg: "JohnMacFarlane.Pandoc" },
  pdf_to_text: { manager: "winget", pkg: "oschwartz10612.Poppler" },
  pdf_to_ppm: { manager: "winget", pkg: "oschwartz10612.Poppler" },
  ffmpeg: { manager: "winget", pkg: "Gyan.FFmpeg" },
  ffprobe: { manager: "winget", pkg: "Gyan.FFmpeg" },
  rsvg_convert: { manager: "scoop", pkg: "librsvg" },
  heif_convert: { manager: "scoop", pkg: "libheif" },
  avif_dec: { manager: "scoop", pkg: "libavif" },
  avif_enc: { manager: "scoop", pkg: "libavif" },
  unrar: { manager: "winget", pkg: "RARLab.WinRAR" },
};

function isExternal(id: EngineId): id is ExternalEngineId {
  return id !== "native_rust";
}

function uniquePackages(ids: EngineId[], map: Record<ExternalEngineId, string>): string[] {
  const seen = new Set<string>();
  const out: string[] = [];
  for (const id of ids) {
    if (!isExternal(id)) continue;
    const pkg = map[id];
    if (!seen.has(pkg)) {
      seen.add(pkg);
      out.push(pkg);
    }
  }
  return out;
}

export function getEngineInstallCommand(
  engineId: EngineId,
  platform: HostPlatform,
): string | null {
  return getCombinedInstallCommand([engineId], platform);
}

export function getCombinedInstallCommand(
  missingIds: EngineId[],
  platform: HostPlatform,
): string | null {
  const externalIds = missingIds.filter(isExternal);
  if (externalIds.length === 0) return null;

  switch (platform) {
    case "linux_arch": {
      const pkgs = uniquePackages(externalIds, ARCH_PACKAGES);
      return pkgs.length > 0 ? `sudo pacman -S ${pkgs.join(" ")}` : null;
    }
    case "linux_debian": {
      const pkgs = uniquePackages(externalIds, DEBIAN_PACKAGES);
      return pkgs.length > 0 ? `sudo apt install ${pkgs.join(" ")}` : null;
    }
    case "linux_fedora": {
      const pkgs = uniquePackages(externalIds, FEDORA_PACKAGES);
      return pkgs.length > 0 ? `sudo dnf install ${pkgs.join(" ")}` : null;
    }
    case "linux_suse": {
      const pkgs = uniquePackages(externalIds, SUSE_PACKAGES);
      return pkgs.length > 0 ? `sudo zypper install ${pkgs.join(" ")}` : null;
    }
    case "macos": {
      const casks = new Set<string>();
      const formulas = new Set<string>();
      for (const id of externalIds) {
        const entry = MACOS_COMMANDS[id];
        if (entry.kind === "cask") casks.add(entry.pkg);
        else formulas.add(entry.pkg);
      }
      const cmds: string[] = [];
      if (formulas.size > 0) {
        cmds.push(`brew install ${Array.from(formulas).join(" ")}`);
      }
      if (casks.size > 0) {
        cmds.push(`brew install --cask ${Array.from(casks).join(" ")}`);
      }
      return cmds.length > 0 ? cmds.join(" && ") : null;
    }
    case "windows": {
      const wingetPkgs = new Set<string>();
      const scoopPkgs = new Set<string>();
      for (const id of externalIds) {
        const entry = WINDOWS_COMMANDS[id];
        if (entry.manager === "winget") wingetPkgs.add(entry.pkg);
        else scoopPkgs.add(entry.pkg);
      }
      const cmds: string[] = [];
      for (const pkg of wingetPkgs) {
        cmds.push(`winget install ${pkg}`);
      }
      if (scoopPkgs.size > 0) {
        cmds.push(`scoop install ${Array.from(scoopPkgs).join(" ")}`);
      }
      return cmds.length > 0 ? cmds.join(" && ") : null;
    }
    case "linux_other": {
      const pkgs = uniquePackages(externalIds, LINUX_OTHER_PACKAGES);
      return pkgs.length > 0 ? pkgs.join(" ") : null;
    }
  }
}
