// @ts-check
import { defineConfig, fontProviders } from "astro/config";
import { napiImageService } from "@astrojs/image-napi";

export default defineConfig({
  image: { service: napiImageService() },
  fonts: [
    {
      provider: fontProviders.google(),
      name: "DM Sans",
      cssVariable: "--font-dm-sans",
      weights: ["300 700"],
      // Keep the optical-size axis: the display headline relies on its tighter large-size cut.
      options: { experimental: { variableAxis: { opsz: [{ min: 9, max: 40 }] } } },
      styles: ["normal"],
      subsets: ["latin"],
      fallbacks: ["system-ui", "sans-serif"],
    },
    {
      provider: fontProviders.google(),
      name: "JetBrains Mono",
      cssVariable: "--font-jetbrains-mono",
      weights: ["400", "500"],
      styles: ["normal"],
      subsets: ["latin"],
      fallbacks: ["ui-monospace", "monospace"],
    },
  ],
});
