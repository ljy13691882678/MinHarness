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
        info.setText("本机 Root 操作一律自动执行，仅清单中的整片数据破坏操作审批：格式化/清空 data、内部存储、恢复出厂。\n"
            + "su、脚本执行、重启、改权限、系统写入、清单个应用、模块管理等均自动放行。"
            + "额外规则为每行一条字面片段，驳回优先。GUI/SSH 的独立规则保持原样。"
            + "规则仅检查可见命令文本，未知脚本内部行为不作推测；下次任务生效。");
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
