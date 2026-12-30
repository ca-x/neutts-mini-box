import { expect, open, test } from "nsh/test";
test("Studio tools", async () => {
  const app = await open("./App.tsx", {
    locale: "zh-CN",
    width: 760,
    height: 680,
  });
  expect(app.texts()).toContain("合成并播放");
  await app.waitFor("本地推理 · 不依赖云端服务");
  await app.press("制作音色");
  expect(app.texts()).toContain("开始录音 · 5 秒");
  await app.press("模型管理");
  expect(app.texts()).toContain("校验文件");
  expect(app.texts()).toContain("校验语言包");
  await app.press("API 服务");
  expect(app.texts()).toContain("启动服务");
});
test("English studio", async () => {
  const app = await open("./App.tsx", {
    locale: "en-US",
    width: 760,
    height: 680,
  });
  expect(app.texts()).toContain("Generate & play");
  await app.press("Models");
  expect(app.texts()).toContain("Install pack");
  await app.press("API server");
  expect(app.texts()).toContain("Start server");
});
