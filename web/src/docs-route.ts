import { defineRouteMiddleware } from "@astrojs/starlight/route-data";
import renderMarkdown from "./docs-markdown";

export const onRequest = defineRouteMiddleware(async (context) => {
  const route = context.locals.starlightRoute;
  route.siteTitleHref = `${import.meta.env.BASE_URL}docs/`;
  if (route.id === "404") return;

  // The theme copies entry.body when the reader selects Copy page.
  route.entry = { ...route.entry, body: await renderMarkdown(route.entry, context) };
});
