import { createContext } from "astro/middleware";
import type { MarkdownRenderer } from "starlight-llm-actions";
import renderSimpleMarkdown from "starlight-llm-actions/internal/simple-markdown";

const renderMarkdown: MarkdownRenderer = (entry, context) => {
  const pageUrl = new URL(`${import.meta.env.BASE_URL}${entry.id}/`, context.site);
  const renderContext = createContext({
    request: new Request(pageUrl),
    defaultLocale: context.currentLocale ?? "en",
    locals: { ...context.locals, markdownPageUrl: pageUrl.href },
  });
  return renderSimpleMarkdown(entry, renderContext);
};

export default renderMarkdown;
