import { describe, expect, it } from "vitest";
import { authorizeParams } from "./authorize-model";

describe("authorizeParams", () => {
  it("keeps every value as the client wrote it", () => {
    const params = authorizeParams(
      "?response_type=code&client_id=c1&redirect_uri=https%3A%2F%2Fclaude.ai%2Fcb" +
        "&code_challenge=abc&code_challenge_method=S256&state=007&scope=mcp",
    );
    expect(params).toEqual({
      response_type: "code",
      client_id: "c1",
      redirect_uri: "https://claude.ai/cb",
      code_challenge: "abc",
      code_challenge_method: "S256",
      scope: "mcp",
      state: "007",
      resource: undefined,
    });
  });

  it("leaves missing required values empty for the server to refuse", () => {
    expect(authorizeParams("").client_id).toBe("");
  });
});
