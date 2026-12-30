export type LocaleCode = "en" | "zh-Hans";

export interface DevicePresetOption {
  id: string;
  displayName: string;
  category: string;
  osVersion: "Win11" | "Win10";
  webglVendor: string;
  webgpuArch: string;
  screenLabel: string;
  hardwareConcurrency: number;
}

export const WINDOWS_DEVICE_PRESETS: DevicePresetOption[] = [
  {
    id: "win11-rtx4060-16c",
    displayName: "Windows 11 Desktop (RTX 4060, 16c, 2K@1.25x)",
    category: "Desktop",
    osVersion: "Win11",
    webglVendor: "NVIDIA RTX 4060",
    webgpuArch: "nvidia / ada-lovelace",
    screenLabel: "2560×1440 @1.25x",
    hardwareConcurrency: 16,
  },
  {
    id: "win11-rtx4070-20c",
    displayName: "Windows 11 Desktop (RTX 4070, 20c, 2K HDR@1.5x)",
    category: "Desktop",
    osVersion: "Win11",
    webglVendor: "NVIDIA RTX 4070",
    webgpuArch: "nvidia / ada-lovelace",
    screenLabel: "2560×1440 P3 HDR @1.5x",
    hardwareConcurrency: 20,
  },
  {
    id: "win11-rtx3070-12c",
    displayName: "Windows 11 Desktop (RTX 3070, 12c, 1080p)",
    category: "Desktop",
    osVersion: "Win11",
    webglVendor: "NVIDIA RTX 3070",
    webgpuArch: "nvidia / ampere",
    screenLabel: "1920×1080 @1.0x",
    hardwareConcurrency: 12,
  },
  {
    id: "win11-intel-iris-xe-8c",
    displayName: "Windows 11 Laptop (Intel Iris Xe, 8c)",
    category: "Laptop",
    osVersion: "Win11",
    webglVendor: "Intel Iris Xe",
    webgpuArch: "intel / gen-12lp",
    screenLabel: "1536×864 @1.25x",
    hardwareConcurrency: 8,
  },
  {
    id: "win11-intel-arc-14c",
    displayName: "Windows 11 Ultrabook (Intel Arc, 14c Touch)",
    category: "Laptop",
    osVersion: "Win11",
    webglVendor: "Intel Arc Graphics",
    webgpuArch: "intel / xe-lpg",
    screenLabel: "1920×1200 P3 @1.5x",
    hardwareConcurrency: 14,
  },
  {
    id: "win11-amd-rx7600-16c",
    displayName: "Windows 11 Desktop (AMD RX 7600, 16c)",
    category: "Desktop",
    osVersion: "Win11",
    webglVendor: "AMD Radeon RX 7600",
    webgpuArch: "amd / rdna-3",
    screenLabel: "1920×1080 @1.0x",
    hardwareConcurrency: 16,
  },
  {
    id: "win10-intel-uhd630-8c",
    displayName: "Windows 10 Workstation (Intel UHD 630, 8c)",
    category: "Workstation",
    osVersion: "Win10",
    webglVendor: "Intel UHD 630",
    webgpuArch: "intel / gen-9",
    screenLabel: "1920×1080 @1.0x (40px Taskbar)",
    hardwareConcurrency: 8,
  },
  {
    id: "win11-amd-radeon-780m-16c",
    displayName: "Windows 11 Laptop (AMD Radeon 780M, 16c)",
    category: "Laptop",
    osVersion: "Win11",
    webglVendor: "AMD Radeon 780M",
    webgpuArch: "amd / rdna-3",
    screenLabel: "1707×1067 @1.5x",
    hardwareConcurrency: 16,
  },
];

export class Translator {
  private readonly dict: Record<string, string>;

  constructor(dict: Record<string, string> = {}) {
    this.dict = dict;
  }

  t(key: string, fallback?: string): string {
    return this.dict[key] ?? fallback ?? key;
  }
}
