package com.minharness.app;

import android.app.Activity;
import android.app.AlertDialog;
import android.text.InputType;
import android.widget.CheckBox;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import org.json.JSONArray;
import org.json.JSONObject;
import java.util.concurrent.ExecutorService;
import java.util.function.Consumer;

/** Local Shell policy only: does not change GUI, SSH, or Root-manager grants. */
final class RootPolicySheet {
    private RootPolicySheet() {}

    static void show(Activity activity, ExecutorService io, Consumer<String> toast) {
        io.execute(() -> {
            try {
                JSONObject response = HarnessApi.getConfig();
                JSONObject cfg = response.optJSONObject("config");
                activity.runOnUiThread(() -> render(activity, io, toast, cfg == null ? new JSONObject() : cfg));
            } catch (Exception e) {
                activity.runOnUiThread(() -> toast.accept("读取 Root 策略失败：" + e.getMessage()));
            }
        });
    }

    private static void render(Activity activity, ExecutorService io, Consumer<String> toast, JSONObject cfg) {
        LinearLayout body = new LinearLayout(activity);
        body.setOrientation(LinearLayout.VERTICAL);
        int pad = Theme.dp(activity, 18);
        body.setPadding(pad, pad, pad, pad);
        TextView info = new TextView(activity);
        info.setText("常规 Root / Shell 指令自动执行；删除、清数据、刷写、重启、系统路径写入及脚本执行等逐次询问。\n"
            + "规则为忽略大小写的字面片段，每行一条；驳回规则优先。仅影响本机 Shell，保留 GUI 和 SSH 的原有审批。"
            + "静态规则按命令文本判断，复杂脚本请逐次确认。保存后从下一次任务生效。");
        info.setTextColor(Theme.TEXT);
        body.addView(info);
        CheckBox strict = new CheckBox(activity);
        strict.setText("严格模式：恢复原版逐次审批和硬拦截");
        strict.setTextColor(Theme.TEXT);
        strict.setChecked("always".equals(cfg.optString("shell_approval_mode", "dangerous_only")));
        body.addView(strict);
        EditText approval = field(activity, body, "额外需要审批的命令片段", cfg.optJSONArray("shell_approval_patterns"));
        EditText denied = field(activity, body, "直接驳回的命令片段", cfg.optJSONArray("shell_denied_patterns"));
        ScrollView scroll = new ScrollView(activity);
        scroll.addView(body);
        new AlertDialog.Builder(activity).setTitle("Root 与 Shell 审批策略").setView(scroll)
            .setNegativeButton("取消", null)
            .setPositiveButton("保存", (d, w) -> {
                final boolean strictMode = strict.isChecked();
                final String approvalText = approval.getText().toString();
                final String deniedText = denied.getText().toString();
                io.execute(() -> {
                    try {
                        JSONObject update = new JSONObject();
                        update.put("shell_approval_mode", strictMode ? "always" : "dangerous_only");
                        update.put("shell_approval_patterns", lines(approvalText));
                        update.put("shell_denied_patterns", lines(deniedText));
                        JSONObject result = HarnessApi.saveConfigJson(update);
                        if (!result.optBoolean("ok", false)) throw new Exception(result.optString("error", "保存失败"));
                        activity.runOnUiThread(() -> toast.accept("Root 策略已保存，下次任务生效"));
                    } catch (Exception e) {
                        activity.runOnUiThread(() -> toast.accept("保存失败：" + e.getMessage()));
                    }
                });
            }).show();
    }

    private static EditText field(Activity activity, LinearLayout body, String title, JSONArray values) {
        TextView label = new TextView(activity);
        label.setText(title);
        label.setTextColor(Theme.TEXT);
        body.addView(label);
        EditText input = new EditText(activity);
        input.setTextColor(Theme.TEXT);
        input.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE);
        input.setMinLines(2);
        StringBuilder text = new StringBuilder();
        if (values != null) for (int i = 0; i < values.length(); i++) {
            if (text.length() > 0) text.append('\n');
            text.append(values.optString(i));
        }
        input.setText(text.toString());
        body.addView(input);
        return input;
    }

    private static JSONArray lines(String text) {
        JSONArray result = new JSONArray();
        for (String line : text.split("\\r?\\n")) if (!line.trim().isEmpty()) result.put(line.trim());
        return result;
    }
}
