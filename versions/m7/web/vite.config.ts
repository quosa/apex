import { defineConfig } from "vite";

export default defineConfig({
  // Relative links, so the same build works at /apex/m1/ and at /.
  base: "./",
  build: { target: "safari16", assetsInlineLimit: 0 },
  // The version file and test fixtures live one level up.
  server: { fs: { allow: [".."] } },
});
