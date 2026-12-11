import { describe, expect, it } from "vitest";
import { codeBlocks, parse } from "./markdownLite";

describe("markdownLite", () => {
  it("splits text, code fences and inline code", () => {
    const p = parse("ใน `CreateOrderRequest` ชื่อ field\n\n```java\n@JsonProperty(\"customerId\")\nprivate Long customerID;\n```\n\nหรือเปลี่ยนชื่อ");
    expect(p.map((x) => x.kind)).toEqual(["text", "code", "text"]);
    expect(p[0]).toEqual({ kind: "text", parts: [{ code: false, text: "ใน " }, { code: true, text: "CreateOrderRequest" }, { code: false, text: " ชื่อ field" }] });
    expect(p[1]).toEqual({ kind: "code", lang: "java", code: '@JsonProperty("customerId")\nprivate Long customerID;' });
  });
  it("keeps a half-written fence as code and never makes HTML", () => {
    const p = parse("ลอง\n```\n<script>alert(1)</script>");
    expect(p[1]).toEqual({ kind: "code", lang: "", code: "<script>alert(1)</script>" });
    expect(codeBlocks("a\n```\nx\n```\nb\n```js\ny\n```")).toEqual(["x", "y"]);
  });
});
