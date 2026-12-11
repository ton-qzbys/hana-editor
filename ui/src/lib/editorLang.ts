import type { Extension } from "@codemirror/state";
import { StreamLanguage } from "@codemirror/language";
import { java } from "@codemirror/lang-java";
import { javascript } from "@codemirror/lang-javascript";
import { html } from "@codemirror/lang-html";
import { css } from "@codemirror/lang-css";
import { json } from "@codemirror/lang-json";
import { yaml } from "@codemirror/lang-yaml";
import { markdown } from "@codemirror/lang-markdown";
import { properties } from "@codemirror/legacy-modes/mode/properties";
import { groovy } from "@codemirror/legacy-modes/mode/groovy";
import type { Lang } from "./files";

/** The CodeMirror language of a file kind. `.env` and Spring `.properties` share the properties mode; Gradle is Groovy. */
export function languageExtension(lang: Lang): Extension {
  switch (lang) {
    case "java": return java();
    case "typescript": return javascript({ typescript: true, jsx: true });
    case "javascript": return javascript({ jsx: true });
    case "html": return html();
    case "css": return css();
    case "json": return json();
    case "yaml": return yaml();
    case "markdown": return markdown();
    case "properties":
    case "env": return StreamLanguage.define(properties);
    case "gradle": return StreamLanguage.define(groovy);
    default: return [];
  }
}
