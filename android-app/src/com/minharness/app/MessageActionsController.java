package com.minharness.app;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.view.View;
import android.widget.TextView;
import org.json.JSONObject;
import java.util.concurrent.ExecutorService;

/** Message actions operate on complete conversation rounds, never half a tool pair. */
final class MessageActionsController {
    interface Host {
        String currentSessionId();
        boolean isRunning();
        void onBusyChanged(boolean busy);
        void onToast(String text);
        void onReload(String sessionId, String recalledText);
    }
    private interface TextSource { String get(); }
    private final Activity activity;
    private final ExecutorService io;
    private final Host host;

    MessageActionsController(Activity activity, ExecutorService io, Host host) {
        this.activity = activity;
        this.io = io;
        this.host = host;
    }

    void bindUser(View row, TextView text, String sid, int turn) {
        View.OnLongClickListener listener = v -> {
            show(sid, turn, () -> text.getText().toString());
            return true;
        };
        row.setOnLongClickListener(listener);
        text.setOnLongClickListener(listener);
    }

    void bindAssistant(AssistantTurnView view, String sid, int turn) {
        View.OnLongClickListener listener = v -> {
            show(sid, turn, () -> {
                String answer = view.answerView.getText().toString();
                return answer.isEmpty() ? view.streamBuf.toString() : answer;
            });
            return true;
        };
        // Text selection's builtin long-press consumes the gesture; offer full-text copy here.
        view.answerView.setTextIsSelectable(false);
        view.root.setOnLongClickListener(listener);
        view.answerView.setOnLongClickListener(listener);
        view.streamPreview.setOnLongClickListener(listener);
    }

    private void show(String boundSid, int turn, TextSource text) {
        String sid = boundSid == null || boundSid.isEmpty() ? host.currentSessionId() : boundSid;
        String[] labels = turn <= 0 ? new String[] { "复制" }
            : new String[] { "复制", "撤回并编辑", "删除此轮及后续", "从此处开分支" };
        new AlertDialog.Builder(activity).setTitle("消息操作")
            .setItems(labels, (dialog, which) -> {
                if (which == 0) {
                    ClipboardManager clipboard = (ClipboardManager) activity.getSystemService(Context.CLIPBOARD_SERVICE);
                    if (clipboard != null) {
                        clipboard.setPrimaryClip(ClipData.newPlainText("MinHarness", text.get()));
                        host.onToast("已复制");
                    }
                    return;
                }
                if (host.isRunning()) {
                    host.onToast("请先停止当前任务，再修改消息或开分支");
                    return;
                }
                if (sid == null || sid.isEmpty() || turn <= 0) {
                    host.onToast("这条消息尚未保存到会话");
                    return;
                }
                String operation = which == 1 ? "recall" : which == 2 ? "delete" : "fork";
                if (which == 3) { edit(sid, turn, operation); return; }
                new AlertDialog.Builder(activity)
                    .setTitle(labels[which])
                    .setMessage("将移除此轮及后续对话，并同步回退 AI 上下文。已经执行的手机操作保持原样。"
                        + (which == 1 ? "本轮原始输入会放回输入框。" : ""))
                    .setNegativeButton("取消", null)
                    .setPositiveButton("确认", (d, w) -> edit(sid, turn, operation)).show();
            }).show();
    }

    private void edit(String sid, int turn, String operation) {
        if (host.isRunning()) { host.onToast("请等待当前任务或消息操作结束"); return; }
        host.onBusyChanged(true);
        io.execute(() -> {
            try {
                JSONObject result = HarnessApi.editSessionTurn(sid, turn, operation);
                if (!result.optBoolean("ok", false)) throw new Exception(result.optString("error", "消息操作失败"));
                String target = result.optString("session_id", sid);
                String recalled = "recall".equals(operation) ? result.optString("recalled_text", "") : null;
                activity.runOnUiThread(() -> {
                    host.onBusyChanged(false);
                    host.onReload(target, recalled);
                    host.onToast("fork".equals(operation) ? "已开新分支，原会话保留" : "已同步更新对话和上下文");
                });
            } catch (Exception e) {
                activity.runOnUiThread(() -> {
                    host.onBusyChanged(false);
                    host.onToast("消息操作失败：" + e.getMessage());
                });
            }
        });
    }
}
