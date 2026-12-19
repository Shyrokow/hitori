import React, { useCallback, useEffect, useRef, useState } from "react";
import {
  AlertCircle,
  Check,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Copy,
  Eye,
  EyeOff,
  ImagePlus,
  Loader2,
  PlugZap,
  Send,
  Settings,
  Sparkles,
  Terminal,
  Trash2,
  Wrench,
  X,
  Zap,
} from "lucide-react";
import {
  getAiProviderPresets,
  getMcpSetupInfo,
  runAiChatTurn,
  testAiConnection,
} from "../../api/tauriBridge";
import type {
  AiConfig,
  AiConnectionCheck,
  AiProviderKind,
  ChatAttachment,
  ChatMessage,
  KpiSnapshot,
  McpSetupInfo,
  ProposedChangeSet,
  ProviderPresetInfo,
  ToolCallTrace,
  WorkspaceDocument,
} from "../../types/hint";

const AI_CONFIG_STORAGE_KEY = "hitori_ai_config_v1";

const FALLBACK_PRESETS: ProviderPresetInfo[] = [
  {
    kind: "Gemini",
    label_ru: "Google Gemini",
    default_base_url: "https://generativelanguage.googleapis.com/v1",
    default_model: "gemini-4-hydrogen",
    requires_api_key: true,
    supports_vision: true,
    preset_models: [
      "gemini-4-hydrogen",
      "gemini-3.5-flash-lite",
      "gemma-4-31b-it",
      "gemini-4-neon",
      "gemini-4-carbon",
    ],
    free_tier_hint_ru:
      "Бесплатный ключ (Free Tier) в Google AI Studio — без карты для моделей Flash-Lite / Gemma",
    key_url: "https://aistudio.google.com/apikey",
  },
  {
    kind: "OpenRouter",
    label_ru: "OpenRouter",
    default_base_url: "https://openrouter.ai/api/v1",
    default_model: "google/gemma-3-27b-it:free",
    requires_api_key: true,
    supports_vision: true,
    preset_models: [
      "google/gemma-3-27b-it:free",
      "meta-llama/llama-3.3-70b-instruct:free",
      "google/gemini-2.5-flash",
      "anthropic/claude-sonnet-4",
    ],
    free_tier_hint_ru:
      "Бесплатные модели с суффиксом :free (ключ OpenRouter создаётся бесплатно)",
    key_url: "https://openrouter.ai/keys",
  },
  {
    kind: "Ollama",
    label_ru: "Ollama (локально)",
    default_base_url: "http://127.0.0.1:11434/v1",
    default_model: "qwen2.5:14b",
    requires_api_key: false,
    supports_vision: true,
    preset_models: ["qwen2.5:14b", "qwen2.5:7b", "llama3.1:8b", "gemma3:12b"],
    free_tier_hint_ru:
      "100% бесплатно и оффлайн без ключей: установите Ollama и запустите ollama pull qwen2.5:14b",
    key_url: "https://ollama.com/download",
  },
  {
    kind: "OpenAi",
    label_ru: "OpenAI",
    default_base_url: "https://api.openai.com/v1",
    default_model: "gpt-4.1-mini",
    requires_api_key: true,
    supports_vision: true,
    preset_models: ["gpt-4.1-mini", "gpt-4.1", "gpt-4o", "o4-mini"],
    free_tier_hint_ru: "Платный API по факту использования (platform.openai.com)",
    key_url: "https://platform.openai.com/api-keys",
  },
  {
    kind: "DeepSeek",
    label_ru: "DeepSeek",
    default_base_url: "https://api.deepseek.com/v1",
    default_model: "deepseek-chat",
    requires_api_key: true,
    supports_vision: false,
    preset_models: ["deepseek-chat", "deepseek-reasoner"],
    free_tier_hint_ru: "Недорогой облачный API DeepSeek (platform.deepseek.com)",
    key_url: "https://platform.deepseek.com/api_keys",
  },
  {
    kind: "CustomOpenAi",
    label_ru: "Свой OpenAI-совместимый",
    default_base_url: "http://127.0.0.1:1234/v1",
    default_model: "local-model",
    requires_api_key: false,
    supports_vision: true,
    preset_models: ["local-model"],
    free_tier_hint_ru:
      "Любой OpenAI-совместимый сервер (LM Studio, vLLM или корпоративный прокси)",
    key_url: "",
  },
];

const DEFAULT_CONFIG: AiConfig = {
  provider: "Gemini",
  api_key: "",
  model: "gemini-4-hydrogen",
  base_url: null,
  temperature: 0.2,
  max_tool_steps: 10,
  auto_apply: false,
};

interface UiChatItem {
  id: string;
  role: "user" | "assistant";
  text: string;
  attachments: ChatAttachment[];
  tool_traces?: ToolCallTrace[];
  proposal?: ProposedChangeSet | null;
  proposalStatus?: "pending" | "applied" | "rejected";
  model_used?: string;
  provider_label?: string;
  total_tokens?: number | null;
  error?: string | null;
}

export interface PendingAiPrompt {
  id: number;
  text: string;
}

interface AiAssistantPanelProps {
  document: WorkspaceDocument;
  pendingPrompt: PendingAiPrompt | null;
  onConsumePendingPrompt: () => void;
  onApplyDocument: (nextDoc: WorkspaceDocument, toastLabel: string) => Promise<void>;
}

function loadSavedConfig(): AiConfig {
  try {
    const raw = localStorage.getItem(AI_CONFIG_STORAGE_KEY);
    if (!raw) return DEFAULT_CONFIG;
    const parsed = JSON.parse(raw) as Partial<AiConfig>;
    return {
      ...DEFAULT_CONFIG,
      ...parsed,
    };
  } catch {
    return DEFAULT_CONFIG;
  }
}

/** Lightweight, safe inline + block Markdown renderer (headings, bold, code, lists, tables). */
const MarkdownView: React.FC<{ text: string }> = ({ text }) => {
  const lines = text.replace(/\r\n/g, "\n").split("\n");
  const blocks: React.ReactNode[] = [];
  let i = 0;

  const renderInline = (line: string, keyPrefix: string): React.ReactNode[] => {
    const tokens = line.split(/(\*\*[^*]+\*\*|`[^`]+`)/g);
    return tokens.map((tok, idx) => {
      if (tok.startsWith("**") && tok.endsWith("**") && tok.length > 4) {
        return <strong key={`${keyPrefix}-b-${idx}`}>{tok.slice(2, -2)}</strong>;
      }
      if (tok.startsWith("`") && tok.endsWith("`") && tok.length > 2) {
        return (
          <code
            key={`${keyPrefix}-c-${idx}`}
            className="px-1 py-0.2 rounded-xs font-mono text-[10.5px]"
            style={{ background: "var(--bg-header)", color: "var(--text-main)" }}
          >
            {tok.slice(1, -1)}
          </code>
        );
      }
      return <React.Fragment key={`${keyPrefix}-t-${idx}`}>{tok}</React.Fragment>;
    });
  };

  while (i < lines.length) {
    const line = lines[i];

    // Markdown table block
    if (
      line.trim().startsWith("|") &&
      i + 1 < lines.length &&
      /^\s*\|[\s:-]+\|/.test(lines[i + 1])
    ) {
      const headerCells = line
        .trim()
        .replace(/^\||\|$/g, "")
        .split("|")
        .map((c) => c.trim());
      i += 2;
      const rows: string[][] = [];
      while (i < lines.length && lines[i].trim().startsWith("|")) {
        rows.push(
          lines[i]
            .trim()
            .replace(/^\||\|$/g, "")
            .split("|")
            .map((c) => c.trim())
        );
        i++;
      }
      blocks.push(
        <div key={`tbl-${i}`} className="overflow-x-auto my-1.5">
          <table className="cad-table w-full text-[10.5px]">
            <thead>
              <tr>
                {headerCells.map((h, ci) => (
                  <th key={ci}>{renderInline(h, `th-${i}-${ci}`)}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              {rows.map((r, ri) => (
                <tr key={ri}>
                  {r.map((cell, ci) => (
                    <td key={ci}>{renderInline(cell, `td-${i}-${ri}-${ci}`)}</td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      );
      continue;
    }

    // Heading
    const headingMatch = line.match(/^(#{1,4})\s+(.*)$/);
    if (headingMatch) {
      blocks.push(
        <div
          key={`h-${i}`}
          className="font-bold mt-2 mb-0.5 text-[12px]"
          style={{ color: "var(--text-main)" }}
        >
          {renderInline(headingMatch[2], `h-${i}`)}
        </div>
      );
      i++;
      continue;
    }

    // Bullet / numbered list
    if (/^\s*([-*•]|\d+\.)\s+/.test(line)) {
      const items: string[] = [];
      while (i < lines.length && /^\s*([-*•]|\d+\.)\s+/.test(lines[i])) {
        items.push(lines[i].replace(/^\s*([-*•]|\d+\.)\s+/, ""));
        i++;
      }
      blocks.push(
        <ul key={`ul-${i}`} className="list-disc pl-4 space-y-0.5 my-1">
          {items.map((it, li) => (
            <li key={li}>{renderInline(it, `li-${i}-${li}`)}</li>
          ))}
        </ul>
      );
      continue;
    }

    if (line.trim() === "") {
      i++;
      continue;
    }

    blocks.push(
      <p key={`p-${i}`} className="my-0.5 leading-relaxed whitespace-pre-wrap">
        {renderInline(line, `p-${i}`)}
      </p>
    );
    i++;
  }

  return <div className="space-y-0.5 text-[11.5px]">{blocks}</div>;
};

const KpiDeltaRow: React.FC<{
  label: string;
  before: number;
  after: number;
  unit: string;
  digits?: number;
  lowerIsBetter?: boolean;
}> = ({ label, before, after, unit, digits = 1, lowerIsBetter = true }) => {
  const diff = after - before;
  const changed = Math.abs(diff) > Math.pow(10, -digits) * 0.5;
  const isGood = lowerIsBetter ? diff < 0 : diff > 0;
  const color = !changed
    ? "var(--text-muted)"
    : isGood
      ? "var(--recovery)"
      : "var(--danger)";
  return (
    <div
      className="flex items-center justify-between px-1.5 py-0.5 rounded-xs text-[10.5px] num"
      style={{ background: "var(--bg-paper)" }}
    >
      <span style={{ color: "var(--text-secondary)" }}>{label}</span>
      <span className="flex items-center gap-1">
        <span style={{ color: "var(--text-muted)" }}>{before.toFixed(digits)}</span>
        <span style={{ color: "var(--text-muted)" }}>→</span>
        <b style={{ color: "var(--text-main)" }}>
          {after.toFixed(digits)} {unit}
        </b>
        {changed && (
          <span className="font-semibold" style={{ color }}>
            ({diff > 0 ? "+" : ""}
            {diff.toFixed(digits)})
          </span>
        )}
      </span>
    </div>
  );
};

const ProposalCard: React.FC<{
  proposal: ProposedChangeSet;
  status: "pending" | "applied" | "rejected";
  onApply: () => void;
  onReject: () => void;
}> = ({ proposal, status, onApply, onReject }) => {
  const b: KpiSnapshot = proposal.before;
  const a: KpiSnapshot = proposal.after;

  return (
    <div
      className="mt-2 rounded-xs border p-2 space-y-1.5"
      style={{
        background:
          status === "applied"
            ? "var(--recovery-soft)"
            : status === "rejected"
              ? "var(--bg-header)"
              : "var(--bg-panel)",
        borderColor:
          status === "applied"
            ? "var(--recovery)"
            : status === "rejected"
              ? "var(--border)"
              : "var(--accent)",
      }}
    >
      <div className="flex items-center justify-between gap-2 text-[11px] font-bold">
        <span
          className="flex items-center gap-1"
          style={{
            color:
              status === "applied"
                ? "var(--recovery)"
                : status === "rejected"
                  ? "var(--text-muted)"
                  : "var(--accent)",
          }}
        >
          {status === "applied" ? (
            <>
              <CheckCircle2 size={13} /> Применено к проекту (Ctrl+Z для отмены)
            </>
          ) : status === "rejected" ? (
            <>Отклонено пользователем</>
          ) : (
            <>
              <Wrench size={12} /> Предложенные изменения (проверено hint-core)
            </>
          )}
        </span>
      </div>

      {/* Concrete actions list */}
      {proposal.actions.length > 0 && (
        <ul className="space-y-0.5 text-[10.5px] pl-3 list-disc" style={{ color: "var(--text-main)" }}>
          {proposal.actions.map((act, idx) => (
            <li key={idx}>{act.description_ru}</li>
          ))}
        </ul>
      )}

      {/* Before -> After KPI Comparison */}
      <div className="space-y-0.5 pt-0.5">
        {(b.num_streams !== a.num_streams || b.num_exchangers !== a.num_exchangers) && (
          <div
            className="flex items-center justify-between px-1.5 py-0.5 rounded-xs text-[10.5px] num"
            style={{ background: "var(--bg-paper)" }}
          >
            <span style={{ color: "var(--text-secondary)" }}>Потоки / ТО / Сплиты</span>
            <b>
              {a.num_streams} / {a.num_exchangers} / {a.num_splits}
            </b>
          </div>
        )}
        <KpiDeltaRow label="Гор. утилита Q_H" before={b.total_hot_utility} after={a.total_hot_utility} unit="кВт" />
        <KpiDeltaRow label="Хол. утилита Q_C" before={b.total_cold_utility} after={a.total_cold_utility} unit="кВт" />
        <KpiDeltaRow
          label="Рекуперация"
          before={b.total_recuperated}
          after={a.total_recuperated}
          unit="кВт"
          lowerIsBetter={false}
        />
        <KpiDeltaRow label="Площадь A" before={b.total_area} after={a.total_area} unit="м²" />
        <KpiDeltaRow label="Затраты TAC" before={b.total_annual_cost} after={a.total_annual_cost} unit="$/г" digits={0} />
        <div
          className="flex items-center justify-between px-1.5 py-0.5 rounded-xs text-[10.5px] num"
          style={{ background: "var(--bg-paper)" }}
        >
          <span style={{ color: "var(--text-secondary)" }}>Ошибки / Предупр.</span>
          <span>
            <b style={{ color: a.error_count > 0 ? "var(--danger)" : "var(--recovery)" }}>
              {a.error_count}
            </b>
            {" / "}
            <b style={{ color: a.warning_count > 0 ? "var(--pinch)" : "var(--recovery)" }}>
              {a.warning_count}
            </b>
          </span>
        </div>
      </div>

      {status === "pending" && (
        <div className="flex items-center gap-1.5 pt-1">
          <button
            className="cad-btn cad-btn-primary flex-1 justify-center py-1 text-[11px]"
            onClick={onApply}
          >
            <Check size={12} /> Применить к проекту
          </button>
          <button className="cad-btn px-2.5 py-1 text-[11px]" onClick={onReject}>
            Отклонить
          </button>
        </div>
      )}
    </div>
  );
};

const ToolTracesBlock: React.FC<{ traces: ToolCallTrace[] }> = ({ traces }) => {
  const [open, setOpen] = useState(false);
  if (traces.length === 0) return null;
  const okCount = traces.filter((t) => t.success).length;
  return (
    <div
      className="mb-1.5 rounded-xs border text-[10.5px]"
      style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
    >
      <button
        type="button"
        className="w-full px-2 py-1 flex items-center justify-between gap-1 text-left font-medium"
        style={{ color: "var(--text-secondary)" }}
        onClick={() => setOpen((v) => !v)}
      >
        <span className="flex items-center gap-1">
          {open ? <ChevronDown size={12} /> : <ChevronRight size={12} />}
          <Wrench size={11} /> Вызовы ядра hint-core: {okCount}/{traces.length}
        </span>
        <span className="text-[10px]" style={{ color: "var(--text-muted)" }}>
          {open ? "скрыть" : "подробнее"}
        </span>
      </button>
      {open && (
        <div className="px-2 pb-1.5 space-y-1 border-t pt-1" style={{ borderColor: "var(--border)" }}>
          {traces.map((tr, i) => (
            <div key={i} className="flex items-start gap-1.5 text-[10px]">
              <span
                className="font-bold shrink-0"
                style={{ color: tr.success ? "var(--recovery)" : "var(--danger)" }}
              >
                {tr.success ? "✓" : "✗"}
              </span>
              <div className="min-w-0">
                <span className="font-semibold" style={{ color: "var(--text-main)" }}>
                  {tr.label_ru}:
                </span>{" "}
                <span style={{ color: "var(--text-secondary)" }}>{tr.summary}</span>
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
};

export const AiAssistantPanel: React.FC<AiAssistantPanelProps> = ({
  document,
  pendingPrompt,
  onConsumePendingPrompt,
  onApplyDocument,
}) => {
  const [presets, setPresets] = useState<ProviderPresetInfo[]>(FALLBACK_PRESETS);
  const [config, setConfig] = useState<AiConfig>(() => loadSavedConfig());
  const [showSettings, setShowSettings] = useState(false);
  const [settingsTab, setSettingsTab] = useState<"api" | "mcp">("api");
  const [mcpInfo, setMcpInfo] = useState<McpSetupInfo | null>(null);
  const [mcpClientTab, setMcpClientTab] = useState<"gemini" | "claude" | "cursor">("gemini");
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [showKey, setShowKey] = useState(false);
  const [connCheck, setConnCheck] = useState<AiConnectionCheck | null>(null);
  const [checkingConn, setCheckingConn] = useState(false);

  const [messages, setMessages] = useState<UiChatItem[]>([]);
  const [inputText, setInputText] = useState("");
  const [attachments, setAttachments] = useState<ChatAttachment[]>([]);
  const [isSending, setIsSending] = useState(false);

  const feedRef = useRef<HTMLDivElement>(null);
  const fileInputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    getAiProviderPresets()
      .then((p) => {
        if (p && p.length > 0) setPresets(p);
      })
      .catch(() => {
        /* fallback presets already loaded */
      });
    getMcpSetupInfo()
      .then((info) => setMcpInfo(info))
      .catch(() => {
        /* ignore outside Tauri */
      });
  }, []);

  const copyText = (id: string, value: string) => {
    navigator.clipboard
      ?.writeText(value)
      .then(() => {
        setCopiedId(id);
        setTimeout(() => setCopiedId((prev) => (prev === id ? null : prev)), 1800);
      })
      .catch(() => {
        /* ignore clipboard errors */
      });
  };

  useEffect(() => {
    try {
      localStorage.setItem(AI_CONFIG_STORAGE_KEY, JSON.stringify(config));
    } catch {
      /* ignore storage errors */
    }
  }, [config]);

  useEffect(() => {
    if (feedRef.current) {
      feedRef.current.scrollTop = feedRef.current.scrollHeight;
    }
  }, [messages, isSending]);

  const activePreset =
    presets.find((p) => p.kind === config.provider) ?? FALLBACK_PRESETS[0];

  const needsKey = activePreset.requires_api_key && !config.api_key.trim();

  const handleSelectProvider = (kind: AiProviderKind) => {
    const preset = presets.find((p) => p.kind === kind) ?? FALLBACK_PRESETS[0];
    setConnCheck(null);
    setConfig((prev) => ({
      ...prev,
      provider: kind,
      model: preset.default_model,
      base_url: null,
    }));
  };

  const handleTestConnection = async () => {
    setCheckingConn(true);
    setConnCheck(null);
    try {
      const res = await testAiConnection(config);
      setConnCheck(res);
    } catch (err) {
      setConnCheck({
        ok: false,
        message: String(err),
        available_models: [],
      });
    } finally {
      setCheckingConn(false);
    }
  };

  const readImageFile = useCallback((file: File) => {
    if (!file.type.startsWith("image/")) return;
    if (file.size > 8 * 1024 * 1024) {
      setMessages((prev) => [
        ...prev,
        {
          id: `err-${Date.now()}`,
          role: "assistant",
          text: "",
          attachments: [],
          error: "Изображение слишком большое (макс. 8 МБ). Уменьшите размер скриншота.",
        },
      ]);
      return;
    }
    const reader = new FileReader();
    reader.onload = () => {
      const dataUrl = typeof reader.result === "string" ? reader.result : "";
      const commaIdx = dataUrl.indexOf(",");
      if (commaIdx < 0) return;
      const base64_data = dataUrl.slice(commaIdx + 1);
      setAttachments((prev) => [
        ...prev,
        {
          mime_type: file.type || "image/png",
          base64_data,
          filename: file.name || "screenshot.png",
        },
      ]);
    };
    reader.readAsDataURL(file);
  }, []);

  const handlePaste = (e: React.ClipboardEvent<HTMLTextAreaElement>) => {
    const items = e.clipboardData?.items;
    if (!items) return;
    for (let i = 0; i < items.length; i++) {
      if (items[i].type.startsWith("image/")) {
        const file = items[i].getAsFile();
        if (file) {
          e.preventDefault();
          readImageFile(file);
        }
      }
    }
  };

  const sendMessage = useCallback(
    async (textOverride?: string) => {
      const text = (textOverride ?? inputText).trim();
      const sendAtts = textOverride ? [] : attachments;
      if ((!text && sendAtts.length === 0) || isSending) return;

      if (needsKey) {
        setShowSettings(true);
        if (textOverride) setInputText(textOverride);
        return;
      }

      const userItem: UiChatItem = {
        id: `u-${Date.now()}`,
        role: "user",
        text,
        attachments: sendAtts,
      };

      const historyForApi: ChatMessage[] = messages
        .filter((m) => !m.error && (m.text.trim().length > 0 || m.attachments.length > 0))
        .slice(-14)
        .map((m) => ({
          role: m.role,
          text: m.text,
          attachments: m.attachments,
        }));

      setMessages((prev) => [...prev, userItem]);
      if (!textOverride) {
        setInputText("");
        setAttachments([]);
      }
      setIsSending(true);

      try {
        const resp = await runAiChatTurn({
          config,
          document,
          history: historyForApi,
          user_message: text,
          attachments: sendAtts,
        });

        let proposalStatus: "pending" | "applied" | "rejected" | undefined =
          resp.proposal ? "pending" : undefined;

        if (resp.proposal && config.auto_apply) {
          await onApplyDocument(
            resp.proposal.document,
            `ИИ применил изменения (${resp.proposal.actions.length} д.)`
          );
          proposalStatus = "applied";
        }

        const assistantItem: UiChatItem = {
          id: `a-${Date.now()}`,
          role: "assistant",
          text: resp.reply,
          attachments: [],
          tool_traces: resp.tool_traces,
          proposal: resp.proposal,
          proposalStatus,
          model_used: resp.model_used,
          provider_label: resp.provider_label,
          total_tokens: resp.total_tokens,
        };
        setMessages((prev) => [...prev, assistantItem]);
      } catch (err) {
        setMessages((prev) => [
          ...prev,
          {
            id: `e-${Date.now()}`,
            role: "assistant",
            text: "",
            attachments: [],
            error: String(err),
          },
        ]);
      } finally {
        setIsSending(false);
      }
    },
    [
      attachments,
      config,
      document,
      inputText,
      isSending,
      messages,
      needsKey,
      onApplyDocument,
    ]
  );

  // React to contextual "Спросить ИИ" triggers from Inspector / BottomDock
  useEffect(() => {
    if (!pendingPrompt) return;
    const text = pendingPrompt.text;
    onConsumePendingPrompt();
    if (needsKey) {
      setShowSettings(true);
      setInputText(text);
    } else {
      void sendMessage(text);
    }
  }, [pendingPrompt, needsKey, onConsumePendingPrompt, sendMessage]);

  const handleApplyProposal = async (msgId: string, prop: ProposedChangeSet) => {
    await onApplyDocument(
      prop.document,
      `Применены изменения ИИ (${prop.actions.length} д.)`
    );
    setMessages((prev) =>
      prev.map((m) => (m.id === msgId ? { ...m, proposalStatus: "applied" } : m))
    );
  };

  const handleRejectProposal = (msgId: string) => {
    setMessages((prev) =>
      prev.map((m) => (m.id === msgId ? { ...m, proposalStatus: "rejected" } : m))
    );
  };

  const quickPrompts =
    document.project.streams.length === 0
      ? [
          {
            label: "Создай классическую задачу Линнхоффа (4 потока)",
            prompt:
              "Импортируй классическую 4-поточную задачу Линнхоффа (ΔT_min = 10 K) и посчитай точку пинча.",
          },
          {
            label: "Как импортировать потоки со скриншота / таблицы?",
            prompt:
              "Объясни кратко, в каком виде можно вставить текст, таблицу из Excel или скриншот, чтобы ты создал проект в Hitori.",
          },
        ]
      : [
          {
            label: "Разбери текущий проект и точку пинча",
            prompt:
              "Проанализируй текущий проект: точку пинча, цели Q_H,min / Q_C,min, правила реализуемости PDM выше и ниже пинча и состояние текущей сети.",
          },
          {
            label: "Собери оптимальную MER-сеть пошагово",
            prompt:
              "Синтезируй полную MER-сеть теплообменников для текущего проекта без переноса тепла через пинч (при необходимости расщепи потоки по правилам CP). Проверь все ошибки и покажи итог.",
          },
          {
            label: "Найди и исправь ошибки в сети",
            prompt:
              "Проверь все ошибки и предупреждения в текущей сети, объясни их физическую причину и предложи конкретное исправление.",
          },
          {
            label: "Оптимизируй ΔT_min по затратам (TAC)",
            prompt:
              "Проведи супертаргетинг по ΔT_min (от 3 до 35 K) и порекомендуй оптимальное ΔT_min с минимумом TAC.",
          },
        ];

  const modelOptions = Array.from(
    new Set([
      ...activePreset.preset_models,
      ...(connCheck?.available_models ?? []),
    ])
  );

  return (
    <div
      className="h-full flex flex-col overflow-hidden"
      style={{ background: "var(--bg-panel)", color: "var(--text-main)" }}
    >
      {/* Header Controls with subtle AI ambient tint */}
      <div
        className="px-3 py-2 border-b flex items-center justify-between gap-1.5 shrink-0"
        style={{ background: "var(--bg-ai-subtle)", borderColor: "var(--border-subtle)" }}
      >
        <div className="flex items-center gap-2 min-w-0">
          <div
            className="w-6 h-6 rounded-lg flex items-center justify-center shrink-0 text-white shadow-2xs"
            style={{ background: "var(--bg-ai-grad)" }}
          >
            <Sparkles size={12} />
          </div>
          <div className="min-w-0">
            <div className="text-[11.5px] font-semibold leading-tight truncate">Hitori AI</div>
            <div className="text-[10px] truncate" style={{ color: "var(--text-muted)" }}>
              {activePreset.label_ru} · {config.model || activePreset.default_model}
            </div>
          </div>
        </div>

        <div className="flex items-center gap-1 shrink-0">
          <button
            type="button"
            className={`cad-btn h-6 px-2 text-[10px] ${config.auto_apply ? "cad-btn-active" : ""}`}
            onClick={() => setConfig((c) => ({ ...c, auto_apply: !c.auto_apply }))}
            title={
              config.auto_apply
                ? "Авторежим ВКЛ: ИИ сразу применяет изменения к проекту (откат Ctrl+Z)"
                : "Безопасный режим: изменения применяются по кнопке «Применить»"
            }
          >
            <Zap size={10} /> {config.auto_apply ? "Авто" : "Подтв."}
          </button>
          <button
            type="button"
            className={`cad-btn-ghost w-6 h-6 justify-center px-0 ${showSettings ? "cad-btn-ghost-active" : ""}`}
            onClick={() => setShowSettings((v) => !v)}
            title="Настройки провайдера, модели и API-ключа"
          >
            <Settings size={13} />
          </button>
          <button
            type="button"
            className="cad-btn-ghost w-6 h-6 justify-center px-0"
            disabled={messages.length === 0 || isSending}
            onClick={() => setMessages([])}
            title="Очистить историю диалога"
          >
            <Trash2 size={13} />
          </button>
        </div>
      </div>

      {/* Collapsible Provider / Free Tier & Subscription (MCP) Settings */}
      {showSettings && (
        <div
          className="px-2.5 py-2 border-b space-y-2 text-[11px] shrink-0 overflow-y-auto max-h-[62%]"
          style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
        >
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-1">
              <button
                type="button"
                className={`cad-btn px-2 py-0.5 text-[10.5px] ${settingsTab === "api" ? "cad-btn-primary" : ""}`}
                onClick={() => setSettingsTab("api")}
              >
                <PlugZap size={11} /> API / Бесплатно / Ollama
              </button>
              <button
                type="button"
                className={`cad-btn px-2 py-0.5 text-[10.5px] ${settingsTab === "mcp" ? "cad-btn-primary" : ""}`}
                onClick={() => setSettingsTab("mcp")}
                title="Подключение к вашей подписке Gemini CLI / Claude Desktop / Cursor / Antigravity через MCP"
              >
                <Terminal size={11} /> Подписка (MCP)
              </button>
            </div>
            <button
              type="button"
              className="text-[10px] underline shrink-0"
              style={{ color: "var(--text-muted)" }}
              onClick={() => setShowSettings(false)}
            >
              Свернуть
            </button>
          </div>

          {settingsTab === "api" ? (
            <>
              <label className="block space-y-0.5">
                <span className="text-[10px]" style={{ color: "var(--text-secondary)" }}>
                  Провайдер
                </span>
                <select
                  className="cad-input w-full text-[11px]"
                  value={config.provider}
                  onChange={(e) => handleSelectProvider(e.target.value as AiProviderKind)}
                >
                  {presets.map((p) => (
                    <option key={p.kind} value={p.kind}>
                      {p.label_ru}
                    </option>
                  ))}
                </select>
              </label>

              {/* Free Tier / Local Quick-Start Hint */}
              <div
                className="p-1.5 rounded-xs border text-[10px] space-y-1"
                style={{
                  background: "var(--bg-panel)",
                  borderColor: "var(--border)",
                  color: "var(--text-secondary)",
                }}
              >
                <div>{activePreset.free_tier_hint_ru}</div>
                {activePreset.key_url && (
                  <div className="flex items-center justify-between gap-1">
                    <span className="font-mono truncate" style={{ color: "var(--accent)" }}>
                      {activePreset.key_url}
                    </span>
                    <button
                      type="button"
                      className="cad-btn px-1.5 py-0.5 text-[9.5px] shrink-0"
                      onClick={() => copyText("key-url", activePreset.key_url)}
                    >
                      {copiedId === "key-url" ? <Check size={10} /> : <Copy size={10} />}
                      {copiedId === "key-url" ? "Скопировано" : "URL"}
                    </button>
                  </div>
                )}
              </div>

              <label className="block space-y-0.5">
                <span className="text-[10px]" style={{ color: "var(--text-secondary)" }}>
                  Модель
                </span>
                <input
                  type="text"
                  list="hitori-ai-models"
                  className="cad-input w-full text-[11px] font-mono"
                  value={config.model}
                  onChange={(e) => setConfig((c) => ({ ...c, model: e.target.value }))}
                  placeholder={activePreset.default_model}
                />
                <datalist id="hitori-ai-models">
                  {modelOptions.map((m) => (
                    <option key={m} value={m} />
                  ))}
                </datalist>
                <div className="flex flex-wrap gap-1 pt-0.5">
                  {activePreset.preset_models.slice(0, 5).map((m) => (
                    <button
                      key={m}
                      type="button"
                      className="px-1.5 py-0.5 rounded-xs border text-[9.5px] font-mono"
                      style={{
                        background: config.model === m ? "var(--accent-soft)" : "var(--bg-panel)",
                        borderColor: config.model === m ? "var(--accent)" : "var(--border)",
                        color: config.model === m ? "var(--accent)" : "var(--text-secondary)",
                      }}
                      onClick={() => setConfig((c) => ({ ...c, model: m }))}
                    >
                      {m}
                    </button>
                  ))}
                </div>
              </label>

              <label className="block space-y-0.5">
                <span className="text-[10px]" style={{ color: "var(--text-secondary)" }}>
                  API-ключ{" "}
                  {!activePreset.requires_api_key && (
                    <span style={{ color: "var(--text-muted)" }}>(необязателен для локального сервера)</span>
                  )}
                </span>
                <div className="flex gap-1">
                  <input
                    type={showKey ? "text" : "password"}
                    className="cad-input flex-1 text-[11px] font-mono"
                    value={config.api_key}
                    onChange={(e) => setConfig((c) => ({ ...c, api_key: e.target.value }))}
                    placeholder={
                      activePreset.requires_api_key ? "Вставьте ваш API-ключ..." : "Оставьте пустым для Ollama"
                    }
                  />
                  <button
                    type="button"
                    className="cad-btn px-1.5"
                    onClick={() => setShowKey((v) => !v)}
                    title={showKey ? "Скрыть ключ" : "Показать ключ"}
                  >
                    {showKey ? <EyeOff size={12} /> : <Eye size={12} />}
                  </button>
                </div>
              </label>

              <label className="block space-y-0.5">
                <span className="text-[10px]" style={{ color: "var(--text-secondary)" }}>
                  Base URL (по умолчанию: {activePreset.default_base_url})
                </span>
                <input
                  type="text"
                  className="cad-input w-full text-[10.5px] font-mono"
                  value={config.base_url ?? ""}
                  onChange={(e) =>
                    setConfig((c) => ({
                      ...c,
                      base_url: e.target.value.trim() ? e.target.value : null,
                    }))
                  }
                  placeholder={activePreset.default_base_url}
                />
              </label>

              <div className="flex items-center justify-between gap-2 pt-0.5">
                <button
                  type="button"
                  className="cad-btn cad-btn-primary px-2.5 py-1 text-[10.5px]"
                  disabled={checkingConn}
                  onClick={handleTestConnection}
                >
                  {checkingConn ? (
                    <Loader2 size={11} className="animate-spin" />
                  ) : (
                    <PlugZap size={11} />
                  )}
                  Проверить подключение
                </button>
                <span className="text-[9.5px] text-right" style={{ color: "var(--text-muted)" }}>
                  Ключ хранится только локально
                </span>
              </div>

              {connCheck && (
                <div className="space-y-1">
                  <div
                    className="p-1.5 rounded-xs border text-[10.5px]"
                    style={{
                      background: connCheck.ok ? "var(--recovery-soft)" : "var(--hot-soft)",
                      borderColor: connCheck.ok ? "var(--recovery)" : "var(--danger)",
                      color: connCheck.ok ? "var(--recovery)" : "var(--danger)",
                    }}
                  >
                    {connCheck.message}
                  </div>
                  {connCheck.ok && connCheck.available_models.length > 0 && (
                    <div className="space-y-0.5">
                      <div className="text-[9.5px]" style={{ color: "var(--text-muted)" }}>
                        Доступные модели (кликните для выбора):
                      </div>
                      <div className="flex flex-wrap gap-1 max-h-20 overflow-y-auto">
                        {connCheck.available_models.slice(0, 24).map((m) => (
                          <button
                            key={m}
                            type="button"
                            className="px-1.5 py-0.5 rounded-xs border text-[9.5px] font-mono"
                            style={{
                              background: config.model === m ? "var(--accent-soft)" : "var(--bg-panel)",
                              borderColor: config.model === m ? "var(--accent)" : "var(--border)",
                              color: config.model === m ? "var(--accent)" : "var(--text-secondary)",
                            }}
                            onClick={() => setConfig((c) => ({ ...c, model: m }))}
                          >
                            {m}
                          </button>
                        ))}
                      </div>
                    </div>
                  )}
                </div>
              )}
            </>
          ) : (
            /* Subscription MCP Setup Tab */
            <div className="space-y-2 text-[10.5px]">
              <p className="leading-relaxed" style={{ color: "var(--text-secondary)" }}>
                Используйте уже оплаченную подписку <b>Gemini CLI</b>, <b>Claude Desktop</b>,{" "}
                <b>Cursor</b> или <b>Antigravity</b> без оплаты API: локальный сервер{" "}
                <code>hitori-mcp.exe</code> открывает <b>20 инженерных инструментов</b> ядра{" "}
                <code>hint-core</code>.
              </p>

              <div
                className="p-1.5 rounded-xs border text-[10px] space-y-0.5"
                style={{
                  background: mcpInfo?.binary_exists ? "var(--recovery-soft)" : "var(--pinch-soft)",
                  borderColor: mcpInfo?.binary_exists ? "var(--recovery)" : "var(--pinch)",
                  color: mcpInfo?.binary_exists ? "var(--recovery)" : "var(--pinch)",
                }}
              >
                <div className="font-semibold">
                  {mcpInfo?.binary_exists
                    ? "✓ Сервер hitori-mcp.exe найден рядом с Hitori.exe"
                    : "⚠ Положите hitori-mcp.exe в ту же папку, что и Hitori.exe"}
                </div>
                {mcpInfo && (
                  <div className="font-mono text-[9.5px] break-all opacity-90">
                    {mcpInfo.binary_path}
                  </div>
                )}
              </div>

              <div className="flex items-center gap-1">
                {(
                  [
                    ["gemini", "Gemini CLI"],
                    ["claude", "Claude Desktop"],
                    ["cursor", "Cursor / AGY"],
                  ] as const
                ).map(([key, label]) => (
                  <button
                    key={key}
                    type="button"
                    className={`cad-btn flex-1 justify-center py-0.5 text-[10px] ${
                      mcpClientTab === key ? "cad-btn-active" : ""
                    }`}
                    onClick={() => setMcpClientTab(key)}
                  >
                    {label}
                  </button>
                ))}
              </div>

              <div className="text-[10px]" style={{ color: "var(--text-muted)" }}>
                {mcpClientTab === "gemini" && (
                  <>
                    Добавьте в <code>~/.gemini/settings.json</code>:
                  </>
                )}
                {mcpClientTab === "claude" && (
                  <>
                    Добавьте в <code>%APPDATA%\Claude\claude_desktop_config.json</code>:
                  </>
                )}
                {mcpClientTab === "cursor" && (
                  <>
                    Добавьте в <code>.cursor/mcp.json</code> или настройки MCP Antigravity:
                  </>
                )}
              </div>

              <div className="relative">
                <pre
                  className="p-2 rounded-xs border font-mono text-[9.5px] overflow-x-auto leading-snug"
                  style={{
                    background: "var(--bg-panel)",
                    borderColor: "var(--border)",
                    color: "var(--text-main)",
                  }}
                >
                  {mcpClientTab === "gemini"
                    ? mcpInfo?.gemini_cli_json ?? "{}"
                    : mcpClientTab === "claude"
                      ? mcpInfo?.claude_desktop_json ?? "{}"
                      : mcpInfo?.cursor_antigravity_json ?? "{}"}
                </pre>
                <button
                  type="button"
                  className="cad-btn absolute top-1.5 right-1.5 px-1.5 py-0.5 text-[9.5px]"
                  onClick={() =>
                    copyText(
                      "mcp-json",
                      mcpClientTab === "gemini"
                        ? mcpInfo?.gemini_cli_json ?? ""
                        : mcpClientTab === "claude"
                          ? mcpInfo?.claude_desktop_json ?? ""
                          : mcpInfo?.cursor_antigravity_json ?? ""
                    )
                  }
                >
                  {copiedId === "mcp-json" ? <Check size={10} /> : <Copy size={10} />}
                  {copiedId === "mcp-json" ? "Скопировано" : "Копировать"}
                </button>
              </div>

              <div
                className="p-1.5 rounded-xs border text-[10px] leading-snug"
                style={{
                  background: "var(--bg-panel)",
                  borderColor: "var(--border)",
                  color: "var(--text-secondary)",
                }}
              >
                <b>Как работать:</b> сохраните проект в <code>.hitori.json</code> (Ctrl+S) и попросите
                ваш ИИ-клиент по подписке открыть и оптимизировать его через MCP-сервер <code>hitori</code>.
                После сохранения Hitori сам заметит изменения и предложит обновить схему в 1 клик!
              </div>
            </div>
          )}
        </div>
      )}

      {/* Chat Messages Feed */}
      <div ref={feedRef} className="flex-1 overflow-y-auto p-3 space-y-2.5">
        {messages.length === 0 && (
          <div className="space-y-3">
            <div
              className="p-3.5 rounded-xl border space-y-2"
              style={{ background: "var(--bg-paper)", borderColor: "var(--border-subtle)" }}
            >
              <div className="flex items-center gap-2 font-semibold text-[12px]">
                <Sparkles size={14} style={{ color: "var(--accent)" }} />
                <span>Инженерный ассистент Hitori</span>
              </div>
              <p className="text-[11px] leading-relaxed" style={{ color: "var(--text-secondary)" }}>
                Расчёты, пинч-проверки, расстановка ТО и сплиты выполняются через точное ядро{" "}
                <b style={{ color: "var(--text-main)" }}>hint-core</b>. Можно вставлять скриншоты таблиц по{" "}
                <b style={{ color: "var(--text-main)" }}>Ctrl+V</b>.
              </p>

              {needsKey && (
                <div
                  className="p-2.5 rounded-lg border space-y-2 text-[10.5px]"
                  style={{
                    background: "var(--pinch-soft)",
                    borderColor: "var(--pinch)",
                    color: "var(--pinch)",
                  }}
                >
                  <div>
                    Подключите <b>бесплатный ключ Google AI Studio</b>, локальный <b>Ollama</b> или
                    вашу <b>подписку через MCP</b>.
                  </div>
                  <div className="flex flex-wrap gap-1.5">
                    <button
                      type="button"
                      className="cad-btn px-2 py-0.5 text-[10px]"
                      onClick={() => {
                        setSettingsTab("api");
                        setShowSettings(true);
                      }}
                    >
                      <PlugZap size={10} /> Бесплатный ключ / Ollama
                    </button>
                    <button
                      type="button"
                      className="cad-btn px-2 py-0.5 text-[10px]"
                      onClick={() => {
                        setSettingsTab("mcp");
                        setShowSettings(true);
                      }}
                    >
                      <Terminal size={10} /> Подписка (MCP)
                    </button>
                  </div>
                </div>
              )}
            </div>

            <div className="space-y-1.5">
              <div className="text-[10px] font-semibold uppercase tracking-wider px-0.5" style={{ color: "var(--text-muted)" }}>
                Рекомендации ИИ
              </div>
              {quickPrompts.map((q, idx) => (
                <button
                  key={idx}
                  type="button"
                  className="w-full text-left px-3 py-2 rounded-xl border text-[11px] font-medium transition-all hover:bg-[var(--bg-hover)] cursor-pointer"
                  style={{
                    background: "var(--bg-paper)",
                    borderColor: "var(--border-subtle)",
                    color: "var(--text-main)",
                  }}
                  onClick={() => void sendMessage(q.prompt)}
                >
                  {q.label}
                </button>
              ))}
            </div>
          </div>
        )}

        {messages.map((msg) => (
          <div
            key={msg.id}
            className={`flex flex-col ${msg.role === "user" ? "items-end" : "items-start"}`}
          >
            <div
              className="max-w-[94%] rounded-xl border px-3 py-2"
              style={
                msg.role === "user"
                  ? {
                      background: "var(--bg-ai-subtle)",
                      borderColor: "var(--accent)",
                      color: "var(--text-main)",
                    }
                  : msg.error
                    ? {
                        background: "var(--hot-soft)",
                        borderColor: "var(--danger)",
                        color: "var(--danger)",
                      }
                    : {
                        background: "var(--bg-paper)",
                        borderColor: "var(--border-subtle)",
                        color: "var(--text-main)",
                      }
              }
            >
              {msg.attachments.length > 0 && (
                <div className="flex flex-wrap gap-1.5 mb-1.5">
                  {msg.attachments.map((att, idx) => (
                    <img
                      key={idx}
                      src={`data:${att.mime_type};base64,${att.base64_data}`}
                      alt={att.filename ?? "Скриншот"}
                      className="max-h-28 rounded-xs border object-contain"
                      style={{ borderColor: "var(--border)" }}
                    />
                  ))}
                </div>
              )}

              {msg.tool_traces && msg.tool_traces.length > 0 && (
                <ToolTracesBlock traces={msg.tool_traces} />
              )}

              {msg.error ? (
                <div className="flex items-start gap-1.5 text-[11px]">
                  <AlertCircle size={13} className="shrink-0 mt-0.5" />
                  <span className="whitespace-pre-wrap break-words">{msg.error}</span>
                </div>
              ) : msg.role === "user" ? (
                <div className="text-[11.5px] whitespace-pre-wrap break-words">{msg.text}</div>
              ) : (
                <MarkdownView text={msg.text} />
              )}

              {msg.proposal && msg.proposalStatus && (
                <ProposalCard
                  proposal={msg.proposal}
                  status={msg.proposalStatus}
                  onApply={() => void handleApplyProposal(msg.id, msg.proposal!)}
                  onReject={() => handleRejectProposal(msg.id)}
                />
              )}

              {msg.role === "assistant" && !msg.error && msg.model_used && (
                <div
                  className="mt-1.5 pt-1 border-t flex items-center justify-between text-[9.5px]"
                  style={{ borderColor: "var(--border)", color: "var(--text-muted)" }}
                >
                  <span>
                    {msg.provider_label} · {msg.model_used}
                  </span>
                  {msg.total_tokens != null && <span>{msg.total_tokens} ток.</span>}
                </div>
              )}
            </div>
          </div>
        ))}

        {isSending && (
          <div
            className="flex items-center gap-2 px-2.5 py-2 rounded-xs border text-[11px]"
            style={{
              background: "var(--bg-paper)",
              borderColor: "var(--border)",
              color: "var(--text-secondary)",
            }}
          >
            <Loader2 size={13} className="animate-spin" style={{ color: "var(--accent)" }} />
            <span>Hitori AI анализирует и считает в hint-core…</span>
          </div>
        )}
      </div>

      {/* Multimodal Attachment Previews + Modern Composer */}
      <div
        className="p-2.5 border-t space-y-2 shrink-0"
        style={{ background: "var(--bg-panel)", borderColor: "var(--border-subtle)" }}
      >
        {attachments.length > 0 && (
          <div className="flex flex-wrap gap-1.5">
            {attachments.map((att, idx) => (
              <div
                key={idx}
                className="relative rounded-lg border p-0.5"
                style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
              >
                <img
                  src={`data:${att.mime_type};base64,${att.base64_data}`}
                  alt={att.filename ?? "Скриншот"}
                  className="h-12 w-12 object-cover rounded-md"
                />
                <button
                  type="button"
                  className="absolute -top-1.5 -right-1.5 w-4 h-4 rounded-full flex items-center justify-center"
                  style={{ background: "var(--danger)", color: "#fff" }}
                  onClick={() => setAttachments((prev) => prev.filter((_, i) => i !== idx))}
                  title="Удалить изображение"
                >
                  <X size={10} />
                </button>
              </div>
            ))}
          </div>
        )}

        <div
          className="flex items-end gap-1.5 p-1.5 rounded-xl border"
          style={{ background: "var(--bg-paper)", borderColor: "var(--border)" }}
        >
          <input
            ref={fileInputRef}
            type="file"
            accept="image/png,image/jpeg,image/webp"
            className="hidden"
            onChange={(e) => {
              const f = e.target.files?.[0];
              if (f) readImageFile(f);
              e.target.value = "";
            }}
          />
          <button
            type="button"
            className="cad-btn-ghost w-7 h-7 justify-center px-0 shrink-0 rounded-lg"
            disabled={isSending}
            onClick={() => fileInputRef.current?.click()}
            title="Прикрепить скриншот таблицы потоков (или вставьте по Ctrl+V)"
          >
            <ImagePlus size={14} />
          </button>

          <textarea
            rows={2}
            className="flex-1 bg-transparent border-0 outline-none text-[11.5px] resize-none leading-snug py-1 px-0.5"
            style={{ color: "var(--text-main)" }}
            placeholder="Спросите про пинч, попросите собрать сеть или вставьте скриншот (Ctrl+V)..."
            value={inputText}
            onChange={(e) => setInputText(e.target.value)}
            onPaste={handlePaste}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !e.shiftKey) {
                e.preventDefault();
                void sendMessage();
              }
            }}
          />

          <button
            type="button"
            className="cad-btn cad-btn-primary w-7 h-7 justify-center px-0 shrink-0 rounded-lg"
            disabled={isSending || (!inputText.trim() && attachments.length === 0)}
            onClick={() => void sendMessage()}
            title="Отправить (Enter)"
          >
            {isSending ? <Loader2 size={13} className="animate-spin" /> : <Send size={13} />}
          </button>
        </div>
      </div>
    </div>
  );
};
