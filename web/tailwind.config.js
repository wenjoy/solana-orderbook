/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{js,ts,jsx,tsx}"],
  theme: {
    extend: {
      colors: {
        surface: {
          DEFAULT: "#0b0e11",
          1: "#1e2329",
          2: "#2b3139",
          3: "#3a414b",
        },
        bid: { DEFAULT: "#0ecb81", dim: "rgba(14,203,129,0.12)" },
        ask: { DEFAULT: "#f6465d", dim: "rgba(246,70,93,0.12)" },
        accent: "#58a6ff",
      },
      fontFamily: {
        mono: ["JetBrains Mono", "ui-monospace", "SFMono-Regular", "monospace"],
        sans: ["Inter", "system-ui", "sans-serif"],
      },
    },
  },
  plugins: [],
};
