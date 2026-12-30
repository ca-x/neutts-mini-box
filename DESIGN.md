# NeuTTS Mini Box
桌面采用 NSH 原生窗口、nsh-ui 表单与 Lucide 图标，遵循 Apple HIG 的内容优先和系统明暗色；浏览器使用相同的信息层次与原生音频控件。合成优先，音色、模型、服务独立分区。使用 background / foreground / muted-foreground / primary / destructive 语义色。可见标签、键盘操作、文本状态，不单靠颜色。动效清单：只使用系统控件按压与焦点，下载显示真实字节进度，无自动动画或视差，无需额外减少动态效果分支。合成及下载互斥；错误保留输入，服务需显式启动。
