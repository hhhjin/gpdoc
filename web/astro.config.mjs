import starlight from "@astrojs/starlight";
import { defineConfig } from "astro/config";
import starlightLlmActions from "starlight-llm-actions";
import starlightThemeBlack from "starlight-theme-black";
import { pluginGroups } from "./src/plugin-groups.mjs";

export default defineConfig({
  site: "https://gpdoc.dev",
  devToolbar: { enabled: false },
  integrations: [
    starlight({
      plugins: [
        starlightThemeBlack({}),
        starlightLlmActions({
          llmsTxt: { promote: ["docs", "docs/quickstart", "docs/concept", "docs/plugins/custom/first-plugin"] },
          renderMarkdown: { module: "./src/docs-markdown.ts" },
          linkAlternate: true,
        }),
        {
          name: "gpdoc-docs-components",
          hooks: {
            "config:setup": ({ config, updateConfig }) => {
              updateConfig({
                components: {
                  ...config.components,
                  ThemeSelect: "./src/components/ThemeToggle.astro",
                },
              });
            },
          },
        },
      ],
      title: "gpdoc",
      description: "Build rich-text editors with Rust and GPUI.",
      social: [{ icon: "github", label: "GitHub", href: "https://github.com/hhhjin/gpdot" }],
      favicon: "/favicon.png",
      head: [
        {
          tag: "style",
          content: `
            /* Provider icons are child components outside the theme's scoped SVG rule. */
            .markdown-actions-item > svg {
              width: 1rem;
              height: 1rem;
              flex-shrink: 0;
            }

            header .social-icons:empty {
              display: none;
            }

            @media (min-width: 64rem) {
              /* Starlight restores scrollTop on the pane when navigating between docs. */
              #starlight__sidebar {
                height: auto;
                bottom: 0;
                overflow-y: auto;
                scrollbar-width: none;
                background-image: linear-gradient(transparent, var(--border), transparent);
                background-position: right top;
                background-repeat: no-repeat;
                background-size: 1px 100%;
              }

              #starlight__sidebar::after {
                display: none;
              }

              #starlight__sidebar > .sidebar-content::after {
                content: none;
              }

              #starlight__sidebar > .sidebar-content {
                padding-bottom: 1.5rem;
                height: auto;
                mask-image: none;
                animation: none;
                overflow: visible;
                flex: none;
              }
            }

            ul.top-level a.entry-link {
              width: 100%;
              height: auto;
              min-height: 30px;
              padding-block: 0.375rem;
              line-height: 1.4;
              overflow-wrap: anywhere;
            }

            ul.top-level a.entry-link > .entry-link-inner {
              width: auto;
            }

            @media (prefers-reduced-motion: no-preference) {
              @view-transition {
                navigation: auto;
              }
            }
          `,
        },
      ],
      routeMiddleware: "./src/docs-route.ts",
      sidebar: [
        {
          label: "Getting started",
          items: [
            { label: "Overview", slug: "docs" },
            { slug: "docs/quickstart" },
            { slug: "docs/concept" },
            { label: "llms.txt", link: "/llms.txt" },
          ],
        },
        {
          label: "Plugins",
          items: [
            { label: "Browse plugins", slug: "docs/plugins" },
            ...pluginGroups.map(({ label, pages }) => ({
              label,
              collapsed: true,
              items: pages.map((page) => ({ slug: `docs/plugins/${page}` })),
            })),
            {
              label: "Build a plugin",
              collapsed: true,
              items: [
                { slug: "docs/plugins/custom/first-plugin" },
                { slug: "docs/plugins/custom/schema" },
                { slug: "docs/plugins/custom/commands" },
                { slug: "docs/plugins/custom/state" },
                { slug: "docs/plugins/custom/input-and-paste" },
                { slug: "docs/plugins/custom/gpui" },
                { slug: "docs/plugins/custom/api" },
              ],
            },
          ],
        },
        {
          label: "Recipes",
          items: [{ slug: "docs/lists" }],
        },
        { slug: "docs/tiptap" },
      ],
    }),
  ],
});
