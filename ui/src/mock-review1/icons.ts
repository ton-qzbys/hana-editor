/** File-type badges for the explorer mock: a letter mark in the file type's colour. */
export const KIND: Record<string, { mark: string; c: string }> = {
  java: { mark: "J", c: "var(--ft-java)" },
  ts: { mark: "TS", c: "var(--ft-ts)" },
  tsx: { mark: "TX", c: "var(--ft-ts)" },
  js: { mark: "JS", c: "var(--ft-js)" },
  json: { mark: "{}", c: "var(--ft-json)" },
  yml: { mark: "Y", c: "var(--ft-yaml)" },
  md: { mark: "M", c: "var(--ft-md)" },
  gradle: { mark: "G", c: "var(--ft-gradle)" },
  properties: { mark: "P", c: "var(--ft-props)" },
  env: { mark: "E", c: "var(--ft-env)" },
  docker: { mark: "D", c: "var(--ft-docker)" },
  git: { mark: "·", c: "var(--wb-muted)" },
};
