function escape(s, i, c, out) {
    out = "";
    for (i = 1; i <= length(s); i++) {
        c = substr(s, i, 1);
        if (c == "\\") out = out "\\\\";
        else if (c == "\"") out = out "\\\"";
        else if (c == "\t") out = out "\\t";
        else if (c == "\r") out = out "\\r";
        else out = out c;
    }
    return out;
}
BEGIN {
    if (run_tests != "true") run_tests = "false";
    printf "{\"channel\":\"stable\",\"mode\":\"debug\",\"edition\":\"2021\",\"crateType\":\"bin\",\"tests\":%s,\"code\":\"", run_tests;
}
{ printf "%s\\n", escape($0); }
END { print "\"}"; }
