export type LocaleCode = "en" | "zh-Hans";

export interface DevicePresetOption {
  id: string;
  displayName: string;
  category: string;
  webglVendor: string;
  hardwareConcurrency: number;
}

export const WINDOWS_DEVICE_PRESETS: DevicePresetOption[] = [
  {
    id: "win11-rtx4060-16c",
    displayName: "Windows 11 Desktop (RTX 4060, 16-core)",
    category: "Desktop",
    webglVendor: "Google Inc. (NVIDIA)",
    hardwareConcurrency: 16,
  },
  {
    id: "win11-rtx3070-12c",
    displayName: "Windows 11 Desktop (RTX 3070, 12-core)",
    category: "Desktop",
    webglVendor: "Google Inc. (NVIDIA)",
    hardwareConcurrency: 12,
  },
  {
    id: "win11-intel-iris-xe-8c",
    displayName: "Windows 11 Laptop (Intel Iris Xe, 8-core)",
    category: "Laptop",
    webglVendor: "Google Inc. (Intel)",
    hardwareConcurrency: 8,
  },
  {
    id: "win11-amd-rx7600-16c",
    displayName: "Windows 11 Desktop (AMD RX 7600, 16-core)",
    category: "Desktop",
    webglVendor: "Google Inc. (AMD)",
    hardwareConcurrency: 16,
  },
  {
    id: "win10-intel-uhd630-8c",
    displayName: "Windows 10 Workstation (Intel UHD 630, 8-core)",
    category: "Workstation",
    webglVendor: "Google Inc. (Intel)",
    hardwareConcurrency: 8,
  },
  {
    id: "win11-amd-radeon-780m-16c",
    displayName: "Windows 11 Laptop (AMD Radeon 780M, 16-core)",
    category: "Laptop",
    webglVendor: "Google Inc. (AMD)",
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
