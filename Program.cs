using System.Drawing;
using System.Net.NetworkInformation;
using System.Runtime.InteropServices;
using Microsoft.Win32;
using Microsoft.Web.WebView2.Core;
using Microsoft.Web.WebView2.WinForms;

namespace Translate;

internal static class Program
{
    private const string RunKeyPath = @"Software\Microsoft\Windows\CurrentVersion\Run";
    private const string AutoStartArgument = "--autostart-minimized";

    [STAThread]
    private static void Main(string[] args)
    {
        ApplicationConfiguration.Initialize();
        Application.Run(new ShellForm(args.Contains(AutoStartArgument, StringComparer.OrdinalIgnoreCase)));
    }

    private sealed class ShellForm : Form
    {
        private const int HotKeyId = 1;
        private readonly WebView2 _webView = new() { Dock = DockStyle.Fill, DefaultBackgroundColor = Color.White };
        private readonly NotifyIcon _notifyIcon;
        private readonly ToolStripMenuItem _autoStartItem;
        private readonly System.Windows.Forms.Timer _retryTimer = new() { Interval = 5000 };
        private readonly Bitmap? _titleIconImage;
        private bool _shown;
        private bool _exitRequested;
        private bool _pageLoadFailed;
        private bool _watchingNetwork;

        public ShellForm(bool startMinimized)
        {
            Text = "Translate";
            FormBorderStyle = FormBorderStyle.None;
            Padding = new Padding(1);
            ClientSize = new Size(620, 520);
            MinimumSize = Size;
            StartPosition = FormStartPosition.CenterScreen;
            BackColor = SystemColors.AppWorkspace;

            using (var stream = typeof(Program).Assembly.GetManifestResourceStream("app.ico"))
            using (var icon = stream is null ? null : new Icon(stream))
            {
                Icon = icon is null ? null : (Icon)icon.Clone();
            }
            _titleIconImage = Icon?.ToBitmap();

            const int titleHeight = 32;
            var titleBar = new Panel
            {
                Dock = DockStyle.Top,
                Height = titleHeight,
                BackColor = SystemColors.Control
            };
            titleBar.MouseDown += DragWindow;

            var titleIcon = new PictureBox
            {
                Dock = DockStyle.Left,
                Width = titleHeight,
                SizeMode = PictureBoxSizeMode.CenterImage,
                Image = _titleIconImage
            };
            titleIcon.MouseDown += DragWindow;

            var titleLabel = new Label
            {
                Dock = DockStyle.Fill,
                Text = Text,
                TextAlign = ContentAlignment.MiddleLeft,
                Padding = new Padding(4, 0, 0, 0)
            };
            titleLabel.MouseDown += DragWindow;

            var helpButton = CreateTitleButton("Help", 52);
            helpButton.Click += (_, _) => MessageBox.Show(
                this,
                "显示/隐藏快捷键：Ctrl + Shift + Win + T\n隐藏快捷键：Esc / Ctrl + W\n移动窗口快捷键：Alt + 方向键",
                "帮助",
                MessageBoxButtons.OK,
                MessageBoxIcon.Information);
            var minimizeButton = CreateTitleButton("—", 46);
            minimizeButton.Click += (_, _) => WindowState = FormWindowState.Minimized;
            var closeButton = CreateTitleButton("✕", 46);
            closeButton.Click += (_, _) => HideMainWindow();

            titleBar.Controls.AddRange([titleLabel, titleIcon, helpButton, minimizeButton, closeButton]);
            Controls.AddRange([_webView, titleBar]);

            var menu = new ContextMenuStrip();
            menu.Items.Add("显示/隐藏", null, (_, _) => ToggleVisibility());
            _autoStartItem = new ToolStripMenuItem("开机自启") { Checked = IsAutoStartEnabled() };
            _autoStartItem.Click += (_, _) =>
            {
                SetAutoStartEnabled(!_autoStartItem.Checked);
                _autoStartItem.Checked = IsAutoStartEnabled();
            };
            menu.Items.Add(_autoStartItem);
            menu.Items.Add(new ToolStripSeparator());
            menu.Items.Add("退出", null, (_, _) => ExitApplication());

            _notifyIcon = new NotifyIcon
            {
                Text = Text,
                Icon = Icon ?? SystemIcons.Application,
                ContextMenuStrip = menu,
                Visible = true
            };
            _notifyIcon.DoubleClick += (_, _) => ShowMainWindow();
            _retryTimer.Tick += (_, _) =>
            {
                _retryTimer.Stop();
                RetryPageLoad();
            };

            Load += OnLoadAsync;
            Resize += (_, _) =>
            {
                if (_shown && WindowState == FormWindowState.Minimized)
                {
                    HideMainWindow();
                }
            };
            FormClosing += (_, e) =>
            {
                if (!_exitRequested && e.CloseReason == CloseReason.UserClosing)
                {
                    e.Cancel = true;
                    HideMainWindow();
                }
            };
            Shown += (_, _) =>
            {
                _shown = true;
                if (startMinimized)
                {
                    BeginInvoke(HideMainWindow);
                }
            };

            if (startMinimized)
            {
                ShowInTaskbar = false;
                WindowState = FormWindowState.Minimized;
                Opacity = 0;
            }
        }

        protected override void OnHandleCreated(EventArgs e)
        {
            base.OnHandleCreated(e);
            RegisterHotKey(Handle, HotKeyId, 0x400E, (uint)Keys.T);
        }

        protected override void OnHandleDestroyed(EventArgs e)
        {
            SetForegroundHotKeys(false);
            UnregisterHotKey(Handle, HotKeyId);
            base.OnHandleDestroyed(e);
        }

        protected override void OnActivated(EventArgs e)
        {
            base.OnActivated(e);
            SetForegroundHotKeys(true);
        }

        protected override void OnDeactivate(EventArgs e)
        {
            SetForegroundHotKeys(false);
            base.OnDeactivate(e);
        }

        private void SetForegroundHotKeys(bool enabled)
        {
            for (var id = 2; id <= 7; id++)
            {
                UnregisterHotKey(Handle, id);
            }
            if (!enabled)
            {
                return;
            }
            RegisterHotKey(Handle, 2, 0x4000, (uint)Keys.Escape);
            RegisterHotKey(Handle, 3, 1, (uint)Keys.Left);
            RegisterHotKey(Handle, 4, 1, (uint)Keys.Up);
            RegisterHotKey(Handle, 5, 1, (uint)Keys.Right);
            RegisterHotKey(Handle, 6, 1, (uint)Keys.Down);
            RegisterHotKey(Handle, 7, 0x4002, (uint)Keys.W);
        }

        private async void OnLoadAsync(object? sender, EventArgs e)
        {
            try
            {
                var environment = await CoreWebView2Environment.CreateAsync(
                    userDataFolder: Path.Combine(Path.GetTempPath(), "Translate", "WebView2"));
                await _webView.EnsureCoreWebView2Async(environment);

                await using var stream = typeof(Program).Assembly.GetManifestResourceStream("app.js");
                if (stream is not null)
                {
                    using var reader = new StreamReader(stream);
                    await _webView.CoreWebView2.AddScriptToExecuteOnDocumentCreatedAsync(await reader.ReadToEndAsync());
                }

                _webView.CoreWebView2.NavigationCompleted += OnNavigationCompleted;
                var settings = _webView.CoreWebView2.Settings;
                settings.IsStatusBarEnabled = false;
                settings.AreDefaultContextMenusEnabled = true;
                settings.AreDevToolsEnabled = false;
                settings.IsZoomControlEnabled = true;
                _webView.Source = new Uri("https://dict.youdao.com/result?word=.");
            }
            catch (Exception ex)
            {
                System.Diagnostics.Debug.WriteLine(ex);
                MessageBox.Show(this, ex.Message, "加载失败", MessageBoxButtons.OK, MessageBoxIcon.Error);
                ExitApplication();
            }
        }

        private void OnNavigationCompleted(object? sender, CoreWebView2NavigationCompletedEventArgs e)
        {
            _pageLoadFailed = !e.IsSuccess;
            if (_pageLoadFailed)
            {
                System.Diagnostics.Debug.WriteLine($"Page navigation failed: {e.WebErrorStatus}");
                if (NetworkInterface.GetIsNetworkAvailable())
                {
                    _retryTimer.Start();
                }
                else
                {
                    WatchNetwork();
                }
                return;
            }

            _retryTimer.Stop();
            UnwatchNetwork();
            if (!Visible || WindowState == FormWindowState.Minimized)
            {
                _ = SuspendWebViewAsync();
            }
        }

        private void WatchNetwork()
        {
            if (_watchingNetwork)
            {
                return;
            }
            NetworkChange.NetworkAvailabilityChanged += OnNetworkAvailabilityChanged;
            _watchingNetwork = true;
        }

        private void UnwatchNetwork()
        {
            if (!_watchingNetwork)
            {
                return;
            }
            NetworkChange.NetworkAvailabilityChanged -= OnNetworkAvailabilityChanged;
            _watchingNetwork = false;
        }

        private void OnNetworkAvailabilityChanged(object? sender, NetworkAvailabilityEventArgs e)
        {
            if (!e.IsAvailable || !IsHandleCreated || IsDisposed)
            {
                return;
            }
            try
            {
                BeginInvoke(() =>
                {
                    UnwatchNetwork();
                    RetryPageLoad();
                });
            }
            catch (InvalidOperationException)
            {
                // Handle destruction raced with the network callback.
            }
        }

        private void RetryPageLoad()
        {
            if (!_pageLoadFailed || _webView.CoreWebView2 is null)
            {
                return;
            }
            if (!NetworkInterface.GetIsNetworkAvailable())
            {
                WatchNetwork();
                return;
            }

            _retryTimer.Stop();
            try
            {
                _webView.CoreWebView2.Resume();
                _webView.CoreWebView2.Reload();
            }
            catch (Exception ex)
            {
                System.Diagnostics.Debug.WriteLine(ex);
                _retryTimer.Start();
            }
        }

        private void ToggleVisibility()
        {
            if (Visible && WindowState != FormWindowState.Minimized && GetForegroundWindow() == Handle)
            {
                HideMainWindow();
            }
            else
            {
                ShowMainWindow();
            }
        }

        private void ShowMainWindow()
        {
            Opacity = 1;
            ShowInTaskbar = true;
            Show();
            WindowState = FormWindowState.Normal;
            SetWindowPos(Handle, -1, 0, 0, 0, 0, 0x0043);
            Activate();
            SetWindowPos(Handle, -2, 0, 0, 0, 0, 0x0043);
            SetForegroundHotKeys(true);

            try
            {
                _webView.CoreWebView2?.Resume();
            }
            catch (COMException ex)
            {
                System.Diagnostics.Debug.WriteLine(ex);
            }
            if (_pageLoadFailed)
            {
                RetryPageLoad();
            }
            _ = FocusSearchInputAsync();
        }

        private void HideMainWindow()
        {
            if (!_shown)
            {
                return;
            }
            SetForegroundHotKeys(false);
            ShowInTaskbar = false;
            WindowState = FormWindowState.Minimized;
            Hide();
            _ = SuspendWebViewAsync();
        }

        private async Task SuspendWebViewAsync()
        {
            try
            {
                if (_webView.CoreWebView2 is not null)
                {
                    await _webView.CoreWebView2.TrySuspendAsync();
                }
            }
            catch (Exception ex) when (ex is COMException or InvalidOperationException)
            {
                System.Diagnostics.Debug.WriteLine(ex);
            }
        }

        private async Task FocusSearchInputAsync()
        {
            try
            {
                _webView.Focus();
                if (_webView.CoreWebView2 is not null)
                {
                    await _webView.CoreWebView2.ExecuteScriptAsync(
                        "document.querySelector('#search_input')?.focus(); document.querySelector('#search_input')?.select(); scrollTo(0, 0)");
                    _webView.Focus();
                }
            }
            catch (Exception ex) when (ex is COMException or InvalidOperationException)
            {
                System.Diagnostics.Debug.WriteLine(ex);
            }
        }

        protected override void WndProc(ref Message m)
        {
            if (m.Msg == 0x0312)
            {
                var offset = (int)m.WParam switch
                {
                    3 => new Point(-20, 0),
                    4 => new Point(0, -20),
                    5 => new Point(20, 0),
                    6 => new Point(0, 20),
                    _ => Point.Empty
                };
                if (!offset.IsEmpty)
                {
                    Location += (Size)offset;
                    return;
                }
                if ((int)m.WParam == HotKeyId)
                {
                    ToggleVisibility();
                    return;
                }
                if ((int)m.WParam is 2 or 7)
                {
                    HideMainWindow();
                    return;
                }
            }

            if (m.Msg == 0x0084 && WindowState == FormWindowState.Normal)
            {
                var point = PointToClient(new Point(
                    unchecked((short)m.LParam),
                    unchecked((short)((long)m.LParam >> 16))));
                var hit = GetResizeHitTest(point);
                if (hit != 1)
                {
                    m.Result = hit;
                    return;
                }
            }
            base.WndProc(ref m);
        }

        private int GetResizeHitTest(Point point)
        {
            const int border = 8;
            var x = point.X <= border ? -1 : point.X >= ClientSize.Width - border ? 1 : 0;
            var y = point.Y <= border ? -1 : point.Y >= ClientSize.Height - border ? 1 : 0;
            return (x, y) switch
            {
                (-1, -1) => 13,
                (1, -1) => 14,
                (-1, 1) => 16,
                (1, 1) => 17,
                (-1, 0) => 10,
                (1, 0) => 11,
                (0, -1) => 12,
                (0, 1) => 15,
                _ => 1
            };
        }

        private void DragWindow(object? sender, MouseEventArgs e)
        {
            if (e.Button != MouseButtons.Left)
            {
                return;
            }
            ReleaseCapture();
            SendMessage(Handle, 0x00A1, 2, 0);
        }

        private void ExitApplication()
        {
            _exitRequested = true;
            Close();
        }

        protected override void Dispose(bool disposing)
        {
            if (disposing)
            {
                UnwatchNetwork();
                _retryTimer.Dispose();
                _notifyIcon.Visible = false;
                _notifyIcon.ContextMenuStrip?.Dispose();
                _notifyIcon.Dispose();
                _titleIconImage?.Dispose();
                Icon?.Dispose();
            }
            base.Dispose(disposing);
        }

        private static Button CreateTitleButton(string text, int width) => new()
        {
            Text = text,
            Dock = DockStyle.Right,
            Width = width,
            FlatStyle = FlatStyle.Flat,
            TabStop = false,
            Margin = Padding.Empty,
            FlatAppearance = { BorderSize = 0 }
        };
    }

    private static bool IsAutoStartEnabled()
    {
        var command = GetAutoStartCommand();
        if (command is null)
        {
            return false;
        }
        using var key = Registry.CurrentUser.OpenSubKey(RunKeyPath);
        return string.Equals(key?.GetValue("Translate") as string, command, StringComparison.OrdinalIgnoreCase);
    }

    private static void SetAutoStartEnabled(bool enabled)
    {
        using var key = Registry.CurrentUser.CreateSubKey(RunKeyPath);
        var command = GetAutoStartCommand();
        if (enabled && command is not null)
        {
            key.SetValue("Translate", command);
        }
        else
        {
            key.DeleteValue("Translate", false);
        }
    }

    private static string? GetAutoStartCommand() => Environment.ProcessPath is { } path
        ? $"\"{path}\" {AutoStartArgument}"
        : null;

    [DllImport("user32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool RegisterHotKey(nint window, int id, uint modifiers, uint virtualKey);

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool UnregisterHotKey(nint window, int id);

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool SetWindowPos(nint window, nint insertAfter, int x, int y, int width, int height, uint flags);

    [DllImport("user32.dll")]
    private static extern nint GetForegroundWindow();

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool ReleaseCapture();

    [DllImport("user32.dll")]
    private static extern nint SendMessage(nint window, int message, int wParam, int lParam);
}
