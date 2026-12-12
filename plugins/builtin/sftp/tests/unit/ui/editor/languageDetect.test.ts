import { describe, expect, it } from "vitest";
import { getLanguageName } from "../../../../ui/utils/languageDetect";

describe("SFTP editor language detection", () => {
  it("supports TypeScript by default and configurable extensions", () => {
    expect(getLanguageName("app.ts")).toBe("TypeScript");
    expect(getLanguageName("component.tsx")).toBe("TSX");
    expect(getLanguageName("types.custom", ["custom"])).toBe("TypeScript");
  });
});
