import "./app.css";

import { createInertiaApp } from "@inertiajs/react";
import { createRoot } from "react-dom/client";

createInertiaApp({
  title: (title) => (title ? `${title} · co-bot` : "co-bot"),
  resolve: (name) => {
    const pages = import.meta.glob("./pages/**/*.tsx", { eager: true });
    const page = pages[`./pages/${name}.tsx`];
    if (!page) throw new Error(`Unknown Inertia page: ${name}`);
    return page as never;
  },
  setup({ el, App, props }) {
    if (!el) throw new Error("Inertia mount element #app is missing");
    createRoot(el).render(<App {...props} />);
  },
});
