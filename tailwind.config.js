/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{js,ts,jsx,tsx}"],
  theme: {
    extend: {
      colors: {
        brand: "#5E6AD2",
        "brand-hover": "#6C77E0",
        bg: "#08090A",
        sidebar: "#0F1011",
        surface: "#141516",
        "surface-subtle": "#191A1B",
        text: "#F7F8F8",
        muted: "#8A8F98",
        "muted-dim": "#62666D",
        urgent: "#F2994A",
        high: "#EB5757",
        done: "#5E6AD2",
        canceled: "#4E4E56",
        found: "#4ADE80",
        border: "#23252A",
        "border-strong": "#34343A",
      },
      fontFamily: {
        sans: ["Inter", "-apple-system", "BlinkMacSystemFont", "sans-serif"],
        mono: ["JetBrains Mono", "ui-monospace", "SFMono-Regular", "monospace"],
      },
      fontSize: {
        h1: ["24px", { lineHeight: "1.2", fontWeight: "600" }],
        h2: ["18px", { lineHeight: "1.3", fontWeight: "600" }],
        body: ["14px", { lineHeight: "1.5", fontWeight: "400" }],
        label: ["12px", { lineHeight: "1.3", fontWeight: "500" }],
        mono: ["13px", { lineHeight: "1.5", fontWeight: "400" }],
      },
      borderRadius: {
        sm: "4px",
        md: "6px",
        lg: "8px",
      },
      boxShadow: {
        popup: "0 4px 16px rgba(0, 0, 0, 0.4)",
        modal: "0 16px 48px rgba(0, 0, 0, 0.5)",
      },
      transitionDuration: {
        DEFAULT: "150ms",
        fast: "120ms",
        max: "200ms",
      },
    },
  },
  plugins: [],
};
