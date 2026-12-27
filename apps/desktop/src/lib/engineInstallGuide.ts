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

type ExternalEngineId = Exclude<EngineId, "native_rust" | "rsvg_convert">;

const ARCH_PACKAGES: Record<ExternalEngineId, string> = {
  libre_office: "libreoffice-fresh",
  pandoc: "pandoc-cli",
  pdf_to_text: "poppler",
  pdf_to_ppm: "poppler",
  ffmpeg: "ffmpeg",
  ffprobe: "ffmpeg",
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
  heif_convert: { kind: "formula", pkg: "libheif" },
  avif_dec: { kind: "formula", pkg: "libavif" },
  avif_enc: { kind: "formula", pkg: "libavif" },
  unrar: { kind: "formula", pkg: "rar" },
};

const WINDOWS_COMMANDS: Partial<Record<ExternalEngineId, string>> = {
  libre_office: "TheDocumentFoundation.LibreOffice",
  pandoc: "JohnMacFarlane.Pandoc",
  pdf_to_text: "oschwartz10612.Poppler",
  pdf_to_ppm: "oschwartz10612.Poppler",
  ffmpeg: "Gyan.FFmpeg",
  ffprobe: "Gyan.FFmpeg",
  unrar: "RARLab.WinRAR",
};

function isExternal(id: EngineId): id is ExternalEngineId {
  return id !== "native_rust" && id !== "rsvg_convert";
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
      for (const id of externalIds) {
        const pkg = WINDOWS_COMMANDS[id];
        if (pkg) wingetPkgs.add(pkg);
      }
      if (wingetPkgs.size === 0) return null;
      return Array.from(wingetPkgs)
        .map(
          (pkg) =>
            `winget install --id ${pkg} --exact --accept-package-agreements --accept-source-agreements`,
        )
        .join(" && ");
    }
    case "linux_other": {
      const pkgs = uniquePackages(externalIds, LINUX_OTHER_PACKAGES);
      return pkgs.length > 0 ? pkgs.join(" ") : null;
    }
  }
}
