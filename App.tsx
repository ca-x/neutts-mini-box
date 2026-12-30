import {
  mount,
  Storage,
  setColorScheme,
  locale,
  signal,
  Text,
  View,
  Scroll,
} from "nsh";
import { FileDialog, Window } from "nsh/desktop";
import {
  Button,
  Field,
  FieldLabel,
  FieldDescription,
  Input,
  Select,
  Switch,
  Tabs,
  TabsContent,
  TabsList,
  TabsTrigger,
  Textarea,
} from "nsh-ui";
import { Icon } from "nsh-icon";
import { AudioWaveform } from "nsh-icon-lucide";
import { Studio } from "neutts-mini-box-native";

interface Voice {
  name: string;
  language: string;
}
interface Asset {
  name: string;
  bytes: number;
  status: string;
}
const languages = [
  "zh",
  "en",
  "en-GB",
  "ja",
  "ko",
  "fr",
  "de",
  "it",
  "pt",
  "es",
].map((value) => ({ value, title: value }));
function App() {
  const ui = signal(locale().startsWith("zh") ? "zh" : "en"),
    theme = signal("system");
  const t = (zh: string, en: string) => (ui() === "zh" ? zh : en);
  function appearance(value: string | null) {
    if (value === "system" || value === "light" || value === "dark") {
      theme.set(value);
      setColorScheme(value);
    }
  }
  void Storage.getItem("theme").then(appearance);
  void Storage.getItem("language").then((v) => {
    if (v) ui.set(v);
  });

  const voice = signal(t("wei", "amelia")),
    voices = signal<Voice[]>([]),
    text = signal(
      t(
        "欢迎来到声音工作室。让我们从一句简单的问候开始。",
        "Welcome to the voice studio. Let’s start with a simple greeting.",
      ),
    ),
    result = signal("");
  const name = signal(""),
    language = signal(t("zh", "en")),
    transcript = signal(
      t(
        "今天天气很好，我们沿着河边的小路，一直走到了公园。",
        "It was a beautiful day, so we walked along the river to the park.",
      ),
    );
  const port = signal("8787"),
    lan = signal(false),
    key = signal(""),
    running = signal(false);
  const autoText = signal(false),
    asrLanguage = signal(t("zh", "en")),
    asrReport = signal(""),
    source = signal("ms"),
    japanese = signal(false),
    report = signal(""),
    status = signal(""),
    busy = signal(false),
    failed = signal(false);
  async function task(label: string, run: () => Promise<string>) {
    if (busy()) return;
    busy.set(true);
    failed.set(false);
    status.set(label);
    try {
      status.set(await run());
    } catch (e) {
      failed.set(true);
      status.set(String(e));
    } finally {
      busy.set(false);
    }
  }
  async function refresh() {
    voices.set(JSON.parse(await Studio.voices()));
    return t(
      "本地推理 · 不依赖云端服务",
      "On-device inference · No cloud required",
    );
  }
  setTimeout(
    () => void task(t("正在载入音色…", "Loading voices…"), refresh),
    0,
  );
  function generate() {
    return task(t("正在合成…", "Generating…"), async () => {
      Studio.stop();
      result.set(await Studio.speak(voice(), text()));
      await Studio.play();
      return t("已生成，可重播或保存", "Ready to replay or save");
    });
  }
  function capture() {
    return task(
      t("正在录音，请朗读原文…", "Recording, read the transcript…"),
      async () => {
        Studio.stop();
        let seconds = 5;
        const timer = setInterval(
          () =>
            status.set(
              --seconds > 0
                ? `${t("录音中", "Recording")} · ${seconds}s`
                : t("正在编码音色…", "Encoding voice…"),
            ),
          1000,
        );
        try {
          const id = name();
          const msg = await Studio.capture(
            id,
            language(),
            autoText() ? "" : transcript(),
          );
          await refresh();
          voice.set(id);
          return msg;
        } finally {
          clearInterval(timer);
        }
      },
    );
  }
  function models(action: string, asr = false) {
    return task(
      action === "check"
        ? t("正在校验模型…", "Checking models…")
        : t("正在下载模型…", "Downloading model…"),
      async () => {
        const timer = setInterval(() => {
          const p = Studio.progress();
          if (p) status.set(p);
        }, 300);
        try {
          const files: Asset[] = JSON.parse(
            asr
              ? await Studio.recognition(asrLanguage(), action !== "check")
              : await Studio.models(action, japanese()),
          );
          (asr ? asrReport : report).set(
            files
              .map(
                (f) =>
                  `${f.name}   ·   ${(f.bytes / 1048576).toFixed(1)} MB   ·   ${f.status}`,
              )
              .join("\n"),
          );
          return files.every((f) => f.status === "Valid")
            ? t("SHA-256 校验通过", "SHA-256 verified")
            : t(
                "发现缺失或损坏文件，请下载修复",
                "Missing or corrupt files. Download to repair.",
              );
        } finally {
          clearInterval(timer);
        }
      },
    );
  }
  function save() {
    return task(t("选择保存位置…", "Choose destination…"), async () => {
      const path = await FileDialog.saveFile({
        fileName: "speech.wav",
        filters: [{ name: "WAV", extensions: ["wav"] }],
      });
      return path ? Studio.save(path) : t("已取消", "Cancelled");
    });
  }
  function toggle() {
    return task(t("正在切换服务…", "Updating service…"), async () => {
      const bind = running()
        ? ""
        : `${lan() ? "0.0.0.0" : "127.0.0.1"}:${port()}`;
      const msg = await Studio.server(bind, key());
      running.set(!running());
      return msg;
    });
  }
  return (
    <View class="flex-1 bg-background">
      <Scroll class="flex-1" contentClass="p-8 gap-6">
        <View class="flex-row items-center gap-3">
          <Icon icon={AudioWaveform} size={32} class="text-primary" />
          <Text class="text-2xl font-semibold text-foreground">
            NeuTTS Mini Box
          </Text>
          <View class="flex-1" />
          <Select
            size="sm"
            class="w-28"
            accessibilityLabel={t("主题", "Appearance")}
            items={[
              { value: "system", title: t("跟随系统", "System") },
              { value: "light", title: t("浅色", "Light") },
              { value: "dark", title: t("深色", "Dark") },
            ]}
            value={theme()}
            onChange={({ value }) => {
              appearance(value);
              void Storage.setItem("theme", theme());
            }}
          />
          <Select
            size="sm"
            class="w-28"
            accessibilityLabel="Language"
            items={[
              { value: "zh", title: "简体中文" },
              { value: "en", title: "English" },
            ]}
            value={ui()}
            onChange={({ value }) => {
              if (value) {
                ui.set(value);
                void Storage.setItem("language", value);
              }
            }}
          />
        </View>
        <Tabs defaultValue="speech" class="gap-6">
          <TabsList variant="line">
            <TabsTrigger value="speech">{t("语音合成", "Speech")}</TabsTrigger>
            <TabsTrigger value="voices">
              {t("制作音色", "Voice studio")}
            </TabsTrigger>
            <TabsTrigger value="models">{t("模型管理", "Models")}</TabsTrigger>
            <TabsTrigger value="api">{t("API 服务", "API server")}</TabsTrigger>
          </TabsList>
          <TabsContent value="speech" class="gap-5">
            <Field>
              <FieldLabel>
                <Text class="text-foreground">{t("朗读音色", "Voice")}</Text>
              </FieldLabel>
              <Select
                items={voices().map((v) => ({
                  value: v.name,
                  title: `${v.name}   ·   ${v.language}`,
                }))}
                value={voice()}
                onChange={({ value }) => value && voice.set(value)}
              />
            </Field>
            <Field>
              <FieldLabel>
                <Text class="text-foreground">{t("朗读文本", "Script")}</Text>
              </FieldLabel>
              <Textarea
                class="h-44"
                value={text()}
                onChange={({ value }) => text.set(value)}
                placeholder={t("输入要合成的内容…", "Enter text…")}
              />
              <FieldDescription>{`${text().length} / 4096   ·   ${t("请使用与音色匹配的语言", "Match the language of the voice")}`}</FieldDescription>
            </Field>
            <View class="flex-row items-center gap-3">
              <Button disabled={busy() || !text().trim()} onPress={generate}>
                {t("合成并播放", "Generate & play")}
              </Button>
              <Button
                variant="outline"
                disabled={!result() || busy()}
                onPress={() => task(t("播放中…", "Playing…"), Studio.play)}
              >
                {t("重播", "Replay")}
              </Button>
              <Button
                variant="ghost"
                disabled={!result()}
                onPress={() => Studio.stop()}
              >
                {t("停止", "Stop")}
              </Button>
              <View class="flex-1" />
              <Button
                variant="outline"
                disabled={!result() || busy()}
                onPress={save}
              >
                {t("保存 WAV", "Save WAV")}
              </Button>
            </View>
            <Text class="text-muted-foreground">{result()}</Text>
          </TabsContent>
          <TabsContent value="voices" class="gap-5">
            <Field>
              <FieldLabel>
                <Text class="text-foreground">
                  {t("音色名称", "Voice name")}
                </Text>
              </FieldLabel>
              <Input
                placeholder={t("例如 reader_01", "e.g. reader_01")}
                value={name()}
                onChange={({ value }) => name.set(value)}
              />
              <FieldDescription>
                {t(
                  "英文、数字、短横线或下划线，最多 48 位。名称也是 API 的 voice 参数。",
                  "Up to 48 letters, digits, dashes or underscores. Also used as the API voice ID.",
                )}
              </FieldDescription>
            </Field>
            <Field>
              <FieldLabel>
                <Text class="text-foreground">
                  {t("录音语言", "Recording language")}
                </Text>
              </FieldLabel>
              <Select
                items={languages}
                value={language()}
                onChange={({ value }) => value && language.set(value)}
              />
            </Field>
            <Switch
              checked={autoText()}
              onChange={({ checked }) => autoText.set(checked)}
            >
              {t(
                "TinyASR 自动识别原文 · 需先下载对应语言包",
                "Auto-transcribe with TinyASR · install the language pack first",
              )}
            </Switch>
            <Field disabled={autoText()}>
              <FieldLabel>
                <Text class="text-foreground">
                  {t(
                    "请在安静环境中朗读以下原文",
                    "Read the transcript in a quiet place",
                  )}
                </Text>
              </FieldLabel>
              <Textarea
                value={transcript()}
                onChange={({ value }) => transcript.set(value)}
              />
              <FieldDescription>
                {t(
                  "仅录制本人或已获授权的声音。录音在本机编码，保存音色和原文。",
                  "Record only with permission. This device stores the encoded voice and transcript.",
                )}
              </FieldDescription>
            </Field>
            <Button
              disabled={
                busy() ||
                !name().trim() ||
                (!autoText() && !transcript().trim())
              }
              onPress={capture}
            >
              {t("开始录音 · 5 秒", "Record for 5 seconds")}
            </Button>
          </TabsContent>
          <TabsContent value="models" class="gap-5">
            <Text class="text-foreground">
              {t(
                "语音合成 · NeuTTS Mini 1",
                "Speech synthesis · NeuTTS Mini 1",
              )}
            </Text>
            <Field>
              <FieldLabel>
                <Text class="text-foreground">
                  {t("下载来源", "Download source")}
                </Text>
              </FieldLabel>
              <Select
                items={[
                  {
                    title: t("ModelScope · 国内", "ModelScope · China"),
                    value: "ms",
                  },
                  {
                    title: t("Hugging Face · 官方", "Hugging Face · Official"),
                    value: "hf",
                  },
                ]}
                value={source()}
                onChange={({ value }) => value && source.set(value)}
              />
              <FieldDescription>
                {t(
                  "安装包内含主模型、解码器及 Voice Encoder。Hugging Face 下载需要 HF_TOKEN。",
                  "Backbone, decoder and Voice Encoder included. Hugging Face requires HF_TOKEN.",
                )}
              </FieldDescription>
            </Field>
            <Switch
              checked={japanese()}
              onChange={({ checked }) => japanese.set(checked)}
            >
              {t(
                "包含日语词典 · 约 103 MB",
                "Include Japanese dictionary · 103 MB",
              )}
            </Switch>
            <View class="flex-row gap-3">
              <Button disabled={busy()} onPress={() => models(source())}>
                {t("下载与修复", "Download & repair")}
              </Button>
              <Button
                variant="outline"
                disabled={busy()}
                onPress={() => models("check")}
              >
                {t("校验文件", "Verify files")}
              </Button>
            </View>
            <Text class="text-foreground">{report()}</Text>
            <Field disabled={busy()}>
              <FieldLabel>
                <Text class="text-foreground">
                  {t("语音识别 · TinyASR", "Speech recognition · TinyASR")}
                </Text>
              </FieldLabel>
              <Select
                items={[
                  { title: "中文 · zh", value: "zh" },
                  {
                    title: "English / Español / Italiano / Português",
                    value: "en",
                  },
                  { title: "日本語", value: "ja" },
                  { title: "한국어", value: "ko" },
                  { title: "Français / Deutsch", value: "fr" },
                  { title: "粤语 · yue", value: "yue" },
                ]}
                value={asrLanguage()}
                onChange={({ value }) => {
                  if (value) {
                    asrLanguage.set(value);
                    asrReport.set("");
                  }
                }}
              />
              <FieldDescription>
                {t(
                  "按需从 GitHub 下载，识别在本机完成。",
                  "Download optional packs from GitHub. Recognition runs locally.",
                )}
              </FieldDescription>
            </Field>
            <View class="flex-row gap-3">
              <Button
                disabled={busy()}
                onPress={() => models("download", true)}
              >
                {t("下载语言包", "Install pack")}
              </Button>
              <Button
                disabled={busy()}
                variant="outline"
                onPress={() => models("check", true)}
              >
                {t("校验语言包", "Verify pack")}
              </Button>
            </View>
            <Text class="text-foreground">{asrReport()}</Text>
          </TabsContent>
          <TabsContent value="api" class="gap-5">
            <Text class="text-foreground">
              POST /v1/audio/speech · MP3 / WAV / PCM
            </Text>
            <Text class="text-foreground">
              POST /v1/audio/transcriptions · TinyASR · WAV
            </Text>
            <Field disabled={running()}>
              <FieldLabel>
                <Text class="text-foreground">{t("监听端口", "Port")}</Text>
              </FieldLabel>
              <Input value={port()} onChange={({ value }) => port.set(value)} />
            </Field>
            <Switch
              disabled={running()}
              checked={lan()}
              onChange={({ checked }) => lan.set(checked)}
            >
              {t("允许局域网访问", "Allow network access")}
            </Switch>
            <Field disabled={running()}>
              <FieldLabel>
                <Text class="text-foreground">API Key</Text>
              </FieldLabel>
              <Input
                masked
                value={key()}
                onChange={({ value }) => key.set(value)}
              />
              <FieldDescription>
                {t(
                  "仅本机访问可留空。局域网至少 16 位，请勿直接暴露到公网。",
                  "Optional on localhost. Use 16+ characters on LAN. Do not expose publicly.",
                )}
              </FieldDescription>
            </Field>
            <Button disabled={busy()} onPress={toggle}>
              {running()
                ? t("停止服务", "Stop server")
                : t("启动服务", "Start server")}
            </Button>
            <Text class="text-muted-foreground">
              {running()
                ? `Web · http://127.0.0.1:${port()}`
                : t("服务已关闭", "Server offline")}
            </Text>
          </TabsContent>
        </Tabs>
      </Scroll>
      <View class="px-8 py-4 border-t border-border">
        <Text class={failed() ? "text-destructive" : "text-muted-foreground"}>
          {status()}
        </Text>
      </View>
    </View>
  );
}
mount(() => (
  <Window
    id="main"
    title="NeuTTS Mini Box"
    defaultSize={{ width: 760, height: 680 }}
    minSize={{ width: 610, height: 520 }}
    restoreBounds
  >
    {App}
  </Window>
));
