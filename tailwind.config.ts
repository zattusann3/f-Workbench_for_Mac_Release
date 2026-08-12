import type { Config } from "tailwindcss";

export default {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      boxShadow: {
        soft: "0 12px 30px rgba(64, 54, 42, 0.08)",
      },
      colors: {
        canvas: "#f7f5f0",
        ink: "#27231f",
        moss: "#416255",
        sand: "#e8e1d5",
      },
    },
  },
  plugins: [],
} satisfies Config;
