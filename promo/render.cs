// ScreenVeil promo video renderer: draws every frame (1920x1080, 60 fps) with GDI+ and streams
// raw frames to FFmpeg. C# 5 so it builds with the csc.exe that ships with Windows.
//
//   render.exe video <ffmpeg.exe> <out.mp4>     render the whole video (no audio)
//   render.exe stills <outDir> <t1> <t2> ...    render single frames as PNG, for checking

using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Drawing.Text;
using System.Globalization;
using System.IO;
using System.Runtime.InteropServices;

static class E
{
    public static double C01(double x) { return x < 0 ? 0 : (x > 1 ? 1 : x); }
    public static double P(double t, double a, double b) { return C01((t - a) / (b - a)); }
    public static double OutCubic(double x) { x = C01(x); return 1 - Math.Pow(1 - x, 3); }
    public static double InOutCubic(double x) { x = C01(x); return x < 0.5 ? 4 * x * x * x : 1 - Math.Pow(-2 * x + 2, 3) / 2; }
    public static double InOutSine(double x) { x = C01(x); return -(Math.Cos(Math.PI * x) - 1) / 2; }
    public static double OutExpo(double x) { x = C01(x); return x >= 1 ? 1 : 1 - Math.Pow(2, -10 * x); }
    public static double OutBack(double x) { x = C01(x); double c1 = 1.70158, c3 = c1 + 1; return 1 + c3 * Math.Pow(x - 1, 3) + c1 * Math.Pow(x - 1, 2); }
    public static double Lerp(double a, double b, double p) { return a + (b - a) * p; }
    /// <summary>1 inside [a,b], easing in over din and out over dout.</summary>
    public static double Win(double t, double a, double b, double din, double dout)
    {
        double i = din <= 0 ? (t >= a ? 1 : 0) : OutCubic(P(t, a, a + din));
        double o = dout <= 0 ? (t <= b ? 1 : 0) : 1 - InOutCubic(P(t, b - dout, b));
        return Math.Min(i, o);
    }
}

static class Pal
{
    public static readonly Color Bg1 = Color.FromArgb(255, 0xFF, 0xF5, 0xF9);
    public static readonly Color Bg2 = Color.FromArgb(255, 0xF2, 0xEB, 0xFF);
    public static readonly Color Text = Color.FromArgb(255, 0x3B, 0x2E, 0x58);
    public static readonly Color Muted = Color.FromArgb(255, 0x85, 0x76, 0x99);
    public static readonly Color Pink = Color.FromArgb(255, 0xE5, 0x8F, 0xB8);
    public static readonly Color Lav = Color.FromArgb(255, 0xB7, 0x9C, 0xF2);
    public static readonly Color Deep = Color.FromArgb(255, 0x1A, 0x14, 0x30);
    public static Color A(Color c, double a) { return Color.FromArgb(Math.Max(0, Math.Min(255, (int)(a * c.A))), c.R, c.G, c.B); }
}

static class G
{
    public const string Regular = "Segoe UI";
    public const string Semi = "Segoe UI Semibold";
    public const string Light = "Segoe UI Light";

    public static void Quality(Graphics g)
    {
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.PixelOffsetMode = PixelOffsetMode.HighQuality;
        g.InterpolationMode = InterpolationMode.HighQualityBilinear;
        g.CompositingQuality = CompositingQuality.HighQuality;
        g.TextRenderingHint = TextRenderingHint.AntiAlias;
    }

    public static GraphicsPath RR(RectangleF r, float rad)
    {
        var p = new GraphicsPath();
        float d = Math.Min(rad * 2, Math.Min(r.Width, r.Height));
        if (d <= 0.5f) { p.AddRectangle(r); return p; }
        p.AddArc(r.X, r.Y, d, d, 180, 90);
        p.AddArc(r.Right - d, r.Y, d, d, 270, 90);
        p.AddArc(r.Right - d, r.Bottom - d, d, d, 0, 90);
        p.AddArc(r.X, r.Bottom - d, d, d, 90, 90);
        p.CloseFigure();
        return p;
    }

    public static void FillRR(Graphics g, RectangleF r, float rad, Color c)
    {
        using (var p = RR(r, rad)) using (var b = new SolidBrush(c)) g.FillPath(b, p);
    }

    /// <summary>A soft drop shadow made of stacked translucent rounded rectangles.</summary>
    public static void Shadow(Graphics g, RectangleF r, float rad, float spread, double alpha, float dy)
    {
        if (alpha <= 0.003) return;
        const int n = 12;
        for (int i = n; i >= 1; i--)
        {
            float e = spread * i / n;
            using (var p = RR(new RectangleF(r.X - e, r.Y - e + dy, r.Width + 2 * e, r.Height + 2 * e), rad + e))
            using (var b = new SolidBrush(Color.FromArgb(Math.Max(1, (int)(alpha * 255 / n)), 70, 40, 100)))
                g.FillPath(b, p);
        }
    }

    public static void Image(Graphics g, Image img, RectangleF dest, RectangleF src, double alpha)
    {
        if (alpha <= 0.002) return;
        var pts = new[] { new PointF(dest.Left, dest.Top), new PointF(dest.Right, dest.Top), new PointF(dest.Left, dest.Bottom) };
        using (var ia = new ImageAttributes())
        {
            ia.SetWrapMode(WrapMode.TileFlipXY);
            if (alpha < 0.998)
            {
                var cm = new ColorMatrix();
                cm.Matrix33 = (float)alpha;
                ia.SetColorMatrix(cm);
            }
            g.DrawImage(img, pts, src, GraphicsUnit.Pixel, ia);
        }
    }

    public static void Image(Graphics g, Image img, RectangleF dest, double alpha)
    {
        Image(g, img, dest, new RectangleF(0, 0, img.Width, img.Height), alpha);
    }

    /// <summary>Text as a path, so it moves and scales smoothly. Returns the path (origin = top-left of the line box) and the cap-center offset.</summary>
    public static GraphicsPath TextPath(string s, string family, float px, out float capCenter)
    {
        var p = new GraphicsPath();
        using (var ff = new FontFamily(family))
        {
            p.AddString(s, ff, (int)FontStyle.Regular, px, new PointF(0, 0), StringFormat.GenericTypographic);
            float baseline = ff.GetCellAscent(FontStyle.Regular) * px / ff.GetEmHeight(FontStyle.Regular);
            capCenter = baseline - px * 0.36f;
        }
        return p;
    }

    public static float TextWidth(string s, string family, float px)
    {
        float cc;
        using (var p = TextPath(s, family, px, out cc)) { var b = p.GetBounds(); return b.Width; }
    }

    /// <summary>Draws text with its horizontal anchor at x (align: -1 left, 0 center, 1 right) and its cap center at y.</summary>
    public static void Text(Graphics g, string s, string family, float px, float x, float y, Brush brush, int align, float scale)
    {
        float cc;
        using (var p = TextPath(s, family, px, out cc))
        {
            var b = p.GetBounds();
            float ax = align < 0 ? b.X : (align > 0 ? b.Right : b.X + b.Width / 2);
            using (var m = new Matrix())
            {
                m.Translate(x, y);
                m.Scale(scale, scale);
                m.Translate(-ax, -cc);
                p.Transform(m);
            }
            g.FillPath(brush, p);
        }
    }

    public static void Text(Graphics g, string s, string family, float px, float x, float y, Color c, int align, float scale)
    {
        if (c.A == 0) return;
        using (var b = new SolidBrush(c)) Text(g, s, family, px, x, y, b, align, scale);
    }

    /// <summary>The four-point sparkle from the logo.</summary>
    public static GraphicsPath Sparkle(float cx, float cy, float r)
    {
        var p = new GraphicsPath();
        float k = r * 0.18f;
        p.AddBezier(cx, cy - r, cx + k, cy - k, cx + k, cy - k, cx + r, cy);
        p.AddBezier(cx + r, cy, cx + k, cy + k, cx + k, cy + k, cx, cy + r);
        p.AddBezier(cx, cy + r, cx - k, cy + k, cx - k, cy + k, cx - r, cy);
        p.AddBezier(cx - r, cy, cx - k, cy - k, cx - k, cy - k, cx, cy - r);
        p.CloseFigure();
        return p;
    }

    public static Bitmap Glow(int size, Color c)
    {
        var bmp = new Bitmap(size, size, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(bmp))
        {
            Quality(g);
            using (var path = new GraphicsPath())
            {
                path.AddEllipse(0, 0, size, size);
                using (var br = new PathGradientBrush(path))
                {
                    br.CenterColor = c;
                    br.SurroundColors = new[] { Color.FromArgb(0, c) };
                    var blend = new Blend(4);
                    blend.Factors = new[] { 0f, 0.35f, 0.75f, 1f };
                    blend.Positions = new[] { 0f, 0.4f, 0.75f, 1f };
                    br.Blend = blend;
                    g.FillPath(br, path);
                }
            }
        }
        return bmp;
    }

    public static void BoxBlur(Bitmap bmp, int radius, int passes)
    {
        var rect = new Rectangle(0, 0, bmp.Width, bmp.Height);
        var data = bmp.LockBits(rect, ImageLockMode.ReadWrite, PixelFormat.Format32bppArgb);
        int w = bmp.Width, h = bmp.Height, stride = data.Stride;
        var buf = new byte[stride * h];
        Marshal.Copy(data.Scan0, buf, 0, buf.Length);
        var tmp = new byte[buf.Length];
        for (int pass = 0; pass < passes; pass++)
        {
            BlurLine(buf, tmp, w, h, stride, radius, true);
            BlurLine(tmp, buf, w, h, stride, radius, false);
        }
        Marshal.Copy(buf, 0, data.Scan0, buf.Length);
        bmp.UnlockBits(data);
    }

    static void BlurLine(byte[] src, byte[] dst, int w, int h, int stride, int r, bool horizontal)
    {
        int lines = horizontal ? h : w, len = horizontal ? w : h;
        int div = r * 2 + 1;
        for (int line = 0; line < lines; line++)
        {
            for (int ch = 0; ch < 4; ch++)
            {
                int sum = 0;
                for (int i = -r; i <= r; i++) sum += src[Idx(line, Math.Max(0, Math.Min(len - 1, i)), ch, stride, horizontal)];
                for (int i = 0; i < len; i++)
                {
                    dst[Idx(line, i, ch, stride, horizontal)] = (byte)(sum / div);
                    int add = Math.Min(len - 1, i + r + 1), rem = Math.Max(0, i - r);
                    sum += src[Idx(line, add, ch, stride, horizontal)] - src[Idx(line, rem, ch, stride, horizontal)];
                }
            }
        }
    }

    static int Idx(int line, int i, int ch, int stride, bool horizontal)
    {
        return horizontal ? line * stride + i * 4 + ch : i * stride + line * 4 + ch;
    }

    public static Bitmap Blurred(Bitmap src, int down, int radius, int passes, Color tint)
    {
        int w = src.Width / down, h = src.Height / down;
        var small = new Bitmap(w, h, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(small))
        {
            g.InterpolationMode = InterpolationMode.HighQualityBilinear;
            g.PixelOffsetMode = PixelOffsetMode.HighQuality;
            Image(g, src, new RectangleF(0, 0, w, h), 1);
        }
        BoxBlur(small, radius, passes);
        var result = new Bitmap(src.Width, src.Height, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(result))
        {
            g.InterpolationMode = InterpolationMode.HighQualityBicubic;
            g.PixelOffsetMode = PixelOffsetMode.HighQuality;
            Image(g, small, new RectangleF(0, 0, src.Width, src.Height), 1);
            using (var b = new SolidBrush(tint)) g.FillRectangle(b, 0, 0, src.Width, src.Height);
        }
        small.Dispose();
        return result;
    }
}

/// <summary>The pretend laptop desktop shown inside the video (all drawn, no real personal content).</summary>
static class Desktop
{
    public const int W = 1920, H = 1080;
    public static readonly RectangleF Chat = new RectangleF(120, 96, 620, 800);
    public static readonly RectangleF Mail = new RectangleF(800, 96, 1000, 450);
    public static readonly RectangleF Doc = new RectangleF(800, 586, 1000, 310);

    public static Bitmap Wallpaper()
    {
        var bmp = new Bitmap(W, H, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(bmp))
        {
            G.Quality(g);
            using (var br = new LinearGradientBrush(new Rectangle(0, 0, W, H), Color.FromArgb(255, 0xBF, 0xB2, 0xF4), Color.FromArgb(255, 0xF9, 0xC8, 0xDC), 35f))
                g.FillRectangle(br, 0, 0, W, H);
            using (var glow = G.Glow(1200, Color.FromArgb(150, 255, 255, 255))) G.Image(g, glow, new RectangleF(-300, -380, 1200, 1200), 1);
            using (var glow = G.Glow(1300, Color.FromArgb(170, 0x9F, 0xC6, 0xF7))) G.Image(g, glow, new RectangleF(1050, 300, 1300, 1300), 1);
            using (var glow = G.Glow(1000, Color.FromArgb(150, 0xF2, 0x9C, 0xC8))) G.Image(g, glow, new RectangleF(500, 480, 1000, 1000), 1);
            // Soft flowing ribbons.
            for (int i = 0; i < 4; i++)
            {
                using (var p = new GraphicsPath())
                {
                    float y = 300 + i * 120;
                    p.AddBezier(-100, y + 260, 500, y - 160, 1100, y + 420, 2050, y - 80);
                    p.AddLine(2050, y - 80, 2050, y + 10);
                    p.AddBezier(2050, y + 10, 1100, y + 520, 500, y - 40, -100, y + 360);
                    p.CloseFigure();
                    using (var b = new SolidBrush(Color.FromArgb(34 - i * 5, 255, 255, 255))) g.FillPath(b, p);
                }
            }
        }
        return bmp;
    }

    public static void Taskbar(Graphics g)
    {
        using (var b = new SolidBrush(Color.FromArgb(205, 252, 249, 255))) g.FillRectangle(b, 0, H - 64, W, 64);
        using (var pen = new Pen(Color.FromArgb(60, 255, 255, 255))) g.DrawLine(pen, 0, H - 64, W, H - 64);
        float cx = W / 2f, y = H - 32;
        Color[] colors = { Color.FromArgb(255, 0x3A, 0x8D, 0xE8), Color.FromArgb(255, 0xF3, 0xB5, 0x4A), Color.FromArgb(255, 0x6C, 0xCB, 0x9A), Color.FromArgb(255, 0xE5, 0x8F, 0xB8), Color.FromArgb(255, 0x9D, 0x7F, 0xE0) };
        // Start button.
        float sx = cx - 190;
        for (int i = 0; i < 4; i++)
            G.FillRR(g, new RectangleF(sx - 14 + (i % 2) * 15, y - 14 + (i / 2) * 15, 13, 13), 2, colors[0]);
        G.FillRR(g, new RectangleF(cx - 150, y - 18, 190, 36), 18, Color.FromArgb(230, 255, 255, 255));
        G.Text(g, "Search", G.Regular, 17, cx - 116, y, Color.FromArgb(255, 120, 110, 140), -1, 1);
        for (int i = 1; i < 5; i++)
            G.FillRR(g, new RectangleF(cx + 60 + (i - 1) * 52, y - 18, 36, 36), 9, colors[i]);
        G.Text(g, "9:41", G.Regular, 18, W - 40, y - 9, Color.FromArgb(255, 60, 50, 80), 1, 1);
        G.Text(g, "22/11/2026", G.Regular, 15, W - 40, y + 13, Color.FromArgb(255, 90, 80, 110), 1, 1);
    }

    static void Window(Graphics g, RectangleF r, string title)
    {
        G.Shadow(g, r, 16, 26, 0.32, 12);
        G.FillRR(g, r, 16, Color.FromArgb(248, 255, 255, 255));
        using (var b = new SolidBrush(Color.FromArgb(255, 0xF7, 0xF3, 0xFC))) g.FillRectangle(b, r.X + 1, r.Y + 1, r.Width - 2, 46);
        G.Text(g, title, G.Semi, 18, r.X + 22, r.Y + 24, Pal.Text, -1, 1);
        using (var pen = new Pen(Color.FromArgb(255, 120, 110, 140), 1.6f))
        {
            float x = r.Right - 30, y = r.Y + 24;
            g.DrawLine(pen, x - 6, y - 6, x + 6, y + 6);
            g.DrawLine(pen, x - 6, y + 6, x + 6, y - 6);
            g.DrawRectangle(pen, x - 52, y - 6, 12, 12);
            g.DrawLine(pen, x - 98, y, x - 86, y);
        }
    }

    static void Bubble(Graphics g, float x, float y, float maxW, string text, bool mine)
    {
        float tw = G.TextWidth(text, G.Regular, 19) + 36;
        float bx = mine ? x + maxW - tw : x;
        G.FillRR(g, new RectangleF(bx, y, tw, 48), 22, mine ? Color.FromArgb(255, 0xF2, 0xB6, 0xD2) : Color.FromArgb(255, 0xEF, 0xEA, 0xF6));
        G.Text(g, text, G.Regular, 19, bx + 18, y + 24, Pal.Text, -1, 1);
    }

    public static Bitmap Compose(Bitmap wallpaper, bool windows, bool doc)
    {
        var bmp = new Bitmap(W, H, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(bmp))
        {
            G.Quality(g);
            g.DrawImage(wallpaper, 0, 0, W, H);
            if (windows) DrawWindows(g);
            if (doc) DrawDoc(g, "", false);
            Taskbar(g);
        }
        return bmp;
    }

    static void DrawWindows(Graphics g)
    {
        DrawChat(g);
        DrawMail(g);
    }

    public static void DrawChat(Graphics g)
    {
        var c = Chat;
        Window(g, c, "Messages  -  Maya");
        float y = c.Y + 80, x = c.X + 26, w = c.Width - 52;
        Bubble(g, x, y, w, "Are you free after work?", false); y += 66;
        Bubble(g, x, y, w, "Yes! Big news first...", true); y += 66;
        Bubble(g, x, y, w, "I got the new job offer!!", true); y += 66;
        Bubble(g, x, y, w, "No way! How much?", false); y += 66;
        Bubble(g, x, y, w, "30% more than now", true); y += 66;
        Bubble(g, x, y, w, "Don't tell anyone yet", true); y += 66;
        Bubble(g, x, y, w, "My lips are sealed", false); y += 66;
        Bubble(g, x, y, w, "Dinner at 8 to celebrate?", false); y += 66;
        Bubble(g, x, y, w, "Perfect, see you there", true);
        G.FillRR(g, new RectangleF(c.X + 22, c.Bottom - 70, c.Width - 44, 48), 24, Color.FromArgb(255, 0xF5, 0xF1, 0xFA));
        G.Text(g, "Type a message", G.Regular, 18, c.X + 46, c.Bottom - 46, Color.FromArgb(255, 150, 140, 170), -1, 1);
    }

    public static void DrawMail(Graphics g)
    {
        var m = Mail;
        Window(g, m, "Inbox  -  4 unread");
        string[,] rows = {
            { "Bank", "Your monthly statement is ready", "9:12" },
            { "HR team", "Confidential: salary review", "8:47" },
            { "Dr. Lee", "Your test results", "Yesterday" },
            { "Alex", "Surprise party plans (shh!)", "Yesterday" },
            { "Landlord", "Rent receipt for November", "Mon" },
        };
        for (int i = 0; i < rows.GetLength(0); i++)
        {
            float ry = m.Y + 70 + i * 74;
            if (i < 4) G.FillRR(g, new RectangleF(m.X + 22, ry + 22, 10, 10), 5, Pal.Pink);
            G.FillRR(g, new RectangleF(m.X + 46, ry + 6, 44, 44), 22, i % 2 == 0 ? Color.FromArgb(255, 0xD9, 0xCB, 0xF8) : Color.FromArgb(255, 0xF8, 0xD3, 0xE4));
            G.Text(g, rows[i, 0].Substring(0, 1), G.Semi, 20, m.X + 68, ry + 28, Pal.Text, 0, 1);
            G.Text(g, rows[i, 0], G.Semi, 20, m.X + 108, ry + 16, Pal.Text, -1, 1);
            G.Text(g, rows[i, 1], G.Regular, 18, m.X + 108, ry + 42, Pal.Muted, -1, 1);
            G.Text(g, rows[i, 2], G.Regular, 16, m.Right - 26, ry + 16, Pal.Muted, 1, 1);
            if (i < rows.GetLength(0) - 1)
                using (var pen = new Pen(Color.FromArgb(255, 0xEE, 0xE8, 0xF5))) g.DrawLine(pen, m.X + 108, ry + 66, m.Right - 22, ry + 66);
        }
    }

    public const string DocTitle = "Project plan - draft";
    public const string DocLine = "Launch the new design on Monday, then review the numbers with the team.";

    public static void DrawDoc(Graphics g, string typed, bool caret)
    {
        var d = Doc;
        Window(g, d, "Notes");
        G.Text(g, DocTitle, G.Semi, 26, d.X + 32, d.Y + 86, Pal.Text, -1, 1);
        if (!string.IsNullOrEmpty(typed)) G.Text(g, typed, G.Regular, 20, d.X + 32, d.Y + 132, Pal.Text, -1, 1);
        if (caret)
        {
            float cw = string.IsNullOrEmpty(typed) ? 0 : G.TextWidth(typed, G.Regular, 20) + 3;
            using (var b = new SolidBrush(Pal.Pink)) g.FillRectangle(b, d.X + 32 + cw, d.Y + 118, 2.5f, 28);
        }
        float[] widths = { 0.86f, 0.92f, 0.7f, 0.8f };
        for (int i = 0; i < widths.Length; i++)
            G.FillRR(g, new RectangleF(d.X + 32, d.Y + 172 + i * 30, (d.Width - 64) * widths[i], 12), 6, Color.FromArgb(255, 0xEC, 0xE6, 0xF4));
    }
}

class Renderer
{
    public const int W = 1920, H = 1080, FPS = 60;
    public const double Duration = 64.0;

    Bitmap bg, glowPink, glowLav, logo, wallpaper, desktop, desktopNoDoc, blurred, soft, empty, frame, screen;
    readonly Random rng = new Random(7);
    readonly List<float[]> sparkles = new List<float[]>();

    public Renderer(string root)
    {
        logo = new Bitmap(Path.Combine(root, "assets", "branding", "logo-512.png"));
        bg = new Bitmap(W, H, PixelFormat.Format32bppPArgb);
        using (var g = Graphics.FromImage(bg))
        using (var br = new LinearGradientBrush(new Rectangle(0, 0, W, H), Pal.Bg1, Pal.Bg2, 30f))
            g.FillRectangle(br, 0, 0, W, H);
        glowPink = G.Glow(900, Color.FromArgb(150, 0xFF, 0xC6, 0xDD));
        glowLav = G.Glow(1000, Color.FromArgb(140, 0xCD, 0xB8, 0xF7));
        wallpaper = Desktop.Wallpaper();
        desktop = Desktop.Compose(wallpaper, true, true);
        desktopNoDoc = Desktop.Compose(wallpaper, true, false);
        blurred = G.Blurred(desktop, 8, 7, 3, Color.FromArgb(90, 0xF6, 0xEE, 0xFF));
        empty = Desktop.Compose(wallpaper, false, false);
        soft = G.Blurred(desktop, 3, 2, 2, Color.FromArgb(0, 0, 0, 0));
        frame = new Bitmap(W, H, PixelFormat.Format32bppPArgb);
        screen = new Bitmap(W, H, PixelFormat.Format32bppPArgb);
        for (int i = 0; i < 26; i++)
            sparkles.Add(new float[] { (float)rng.NextDouble() * W, (float)rng.NextDouble() * H, 6 + (float)rng.NextDouble() * 14, (float)rng.NextDouble() * 6.28f, 0.5f + (float)rng.NextDouble() });
    }

    // ------------------------------------------------------------------ scene timeline
    const double T_INTRO = 6.4, T_DEVICE = 12.0, T_FEATURES = 41.6, T_OFFLINE = 49.8, T_OUTRO = 55.6;

    public Bitmap Frame(double t)
    {
        using (var g = Graphics.FromImage(frame))
        {
            G.Quality(g);
            if (t < T_INTRO) Hook(g, t);
            else if (t < T_INTRO + 0.9) { Hook(g, t); CircleReveal(g, t); }
            else
            {
                PastelBackground(g, t);
                double p;
                if (t < T_DEVICE) Intro(g, t, 1);
                else if (t < T_DEVICE + 0.7) { p = E.InOutCubic(E.P(t, T_DEVICE, T_DEVICE + 0.7)); Intro(g, t, 1 - p); Device(g, t, p); }
                else if (t < T_FEATURES) Device(g, t, 1);
                else if (t < T_FEATURES + 0.7) { p = E.InOutCubic(E.P(t, T_FEATURES, T_FEATURES + 0.7)); Device(g, t, 1 - p); Features(g, t); }
                else if (t < T_OFFLINE) Features(g, t);
                else if (t < T_OUTRO) Offline(g, t);
                else Outro(g, t);
            }

            // Gentle fade-in at the start and fade-out at the end.
            double black = Math.Max(1 - E.P(t, 0, 0.8), E.P(t, Duration - 1.4, Duration));
            if (black > 0.001)
                using (var b = new SolidBrush(Color.FromArgb((int)(255 * black), t < 10 ? Pal.Deep : Pal.Bg1))) g.FillRectangle(b, 0, 0, W, H);
        }
        return frame;
    }

    void PastelBackground(Graphics g, double t)
    {
        g.CompositingMode = CompositingMode.SourceCopy;
        g.DrawImageUnscaled(bg, 0, 0);
        g.CompositingMode = CompositingMode.SourceOver;
        float a = (float)(Math.Sin(t * 0.35) * 120), b = (float)(Math.Cos(t * 0.27) * 100);
        G.Image(g, glowPink, new RectangleF(-200 + a, -250 + b, 900, 900), 1);
        G.Image(g, glowLav, new RectangleF(1180 - a, 420 - b, 1000, 1000), 1);
    }

    void Sparkles(Graphics g, double t, double alpha, Color c)
    {
        if (alpha <= 0.01) return;
        foreach (var s in sparkles)
        {
            double tw = 0.5 + 0.5 * Math.Sin(t * 1.6 * s[4] + s[3]);
            float y = (float)(s[1] - t * 12 * s[4]);
            y = ((y % H) + H) % H;
            using (var p = G.Sparkle(s[0], y, (float)(s[2] * (0.6 + 0.4 * tw))))
            using (var b = new SolidBrush(Pal.A(c, alpha * (0.25 + 0.6 * tw))))
                g.FillPath(b, p);
        }
    }

    // ------------------------------------------------------------------ 1. hook (0 - 6.4)
    void Hook(Graphics g, double t)
    {
        g.Clear(Pal.Deep);
        double z = E.Lerp(1.12, 1.0, E.InOutSine(E.P(t, 0, 6.4)));
        float w = (float)(W * z), h = (float)(H * z);
        G.Image(g, soft, new RectangleF((W - w) / 2, (H - h) / 2 - 20, w, h), 1);
        // A purple dusk over the desktop, plus a vignette.
        using (var b = new SolidBrush(Color.FromArgb(150, 0x1A, 0x14, 0x30))) g.FillRectangle(b, 0, 0, W, H);
        // A darker band behind the words so they read clearly.
        using (var br = new LinearGradientBrush(new RectangleF(0, 380, W, 380), Color.FromArgb(0, 0x12, 0x0D, 0x22), Color.FromArgb(150, 0x12, 0x0D, 0x22), 90f))
        {
            var blend = new Blend(3);
            blend.Factors = new[] { 0f, 1f, 0f };
            blend.Positions = new[] { 0f, 0.5f, 1f };
            br.Blend = blend;
            g.FillRectangle(br, 0, 380, W, 380);
        }
        using (var path = new GraphicsPath())
        {
            path.AddEllipse(-W * 0.25f, -H * 0.35f, W * 1.5f, H * 1.7f);
            using (var br = new PathGradientBrush(path))
            {
                br.CenterColor = Color.FromArgb(0, 0x1A, 0x14, 0x30);
                br.SurroundColors = new[] { Color.FromArgb(235, 0x10, 0x0C, 0x1F) };
                g.FillRectangle(br, 0, 0, W, H);
            }
        }

        // The onlooker: an eye that opens as "someone leans in".
        double eye = E.OutBack(E.P(t, 2.25, 2.85)) * (1 - E.InOutCubic(E.P(t, 5.5, 6.2)));
        double blink = 1 - 0.9 * Math.Max(0, 1 - Math.Abs(t - 4.4) / 0.09);
        if (eye > 0.01) DrawEye(g, W / 2f, 300, 150 * (float)(0.85 + 0.15 * eye), (float)(eye * blink), eye);

        Line(g, t, 0.9, "You're in a café.", 470, Color.White);
        Line(g, t, 2.3, "Someone leans in…", 560, Color.White);
        // "your screen is wide open." with "wide open" in pink.
        double p3 = E.OutCubic(E.P(t, 3.8, 4.4)) * (1 - E.InOutCubic(E.P(t, 5.6, 6.3)));
        if (p3 > 0.01)
        {
            float left = G.TextWidth("your screen is ", G.Semi, 78), right = G.TextWidth("wide open.", G.Semi, 78);
            float x0 = W / 2f - (left + right + 18) / 2, y = 660 + (float)((1 - p3) * 30);
            G.Text(g, "your screen is", G.Semi, 78, x0, y, Pal.A(Color.White, p3), -1, 1);
            double glow = E.OutCubic(E.P(t, 4.1, 4.6));
            G.Text(g, "wide open.", G.Semi, 78, x0 + left + 18, y, Pal.A(Color.FromArgb(255, 0xF6, 0x9E, 0xC6), p3), -1, (float)(1 + 0.04 * Math.Sin(glow * Math.PI)));
        }
    }

    void Line(Graphics g, double t, double at, string s, float y, Color c)
    {
        double p = E.OutCubic(E.P(t, at, at + 0.6)) * (1 - E.InOutCubic(E.P(t, 5.6, 6.3)));
        if (p <= 0.01) return;
        G.Text(g, s, G.Semi, 78, W / 2f, y + (float)((1 - p) * 30), Pal.A(c, p), 0, 1);
    }

    void DrawEye(Graphics g, float cx, float cy, float r, float open, double alpha)
    {
        float h = r * 0.55f * Math.Max(0.04f, open);
        using (var p = new GraphicsPath())
        {
            p.AddBezier(cx - r, cy, cx - r * 0.45f, cy - h * 1.6f, cx + r * 0.45f, cy - h * 1.6f, cx + r, cy);
            p.AddBezier(cx + r, cy, cx + r * 0.45f, cy + h * 1.6f, cx - r * 0.45f, cy + h * 1.6f, cx - r, cy);
            p.CloseFigure();
            using (var b = new SolidBrush(Pal.A(Color.FromArgb(255, 0xFF, 0xF4, 0xFA), alpha))) g.FillPath(b, p);
            var clip = g.Clip;
            g.SetClip(p, CombineMode.Intersect);
            float ir = r * 0.42f, look = 0;
            using (var br = new LinearGradientBrush(new RectangleF(cx - ir, cy - ir, ir * 2, ir * 2), Pal.Pink, Pal.Lav, 45f))
            {
                var pal = br.LinearColors; pal[0] = Pal.A(Pal.Pink, alpha); pal[1] = Pal.A(Pal.Lav, alpha); br.LinearColors = pal;
                g.FillEllipse(br, cx - ir + look, cy - ir, ir * 2, ir * 2);
            }
            using (var b = new SolidBrush(Pal.A(Pal.Deep, alpha))) g.FillEllipse(b, cx - ir * 0.45f, cy - ir * 0.45f, ir * 0.9f, ir * 0.9f);
            using (var b = new SolidBrush(Pal.A(Color.White, alpha * 0.9))) g.FillEllipse(b, cx + ir * 0.12f, cy - ir * 0.42f, ir * 0.3f, ir * 0.3f);
            g.Clip = clip;
            using (var pen = new Pen(Pal.A(Color.FromArgb(255, 0xF6, 0x9E, 0xC6), alpha), 5)) g.DrawPath(pen, p);
        }
    }

    void CircleReveal(Graphics g, double t)
    {
        double p = E.InOutCubic(E.P(t, T_INTRO, T_INTRO + 0.9));
        float r = (float)(p * 1250);
        using (var path = new GraphicsPath())
        {
            path.AddEllipse(W / 2f - r, H / 2f - r, r * 2, r * 2);
            var clip = g.Clip;
            g.SetClip(path);
            PastelBackground(g, t);
            Intro(g, t, 1);
            g.Clip = clip;
            using (var pen = new Pen(Pal.A(Color.White, 0.8 * (1 - p)), 10)) g.DrawPath(pen, path);
        }
    }

    // ------------------------------------------------------------------ 2. intro (6.4 - 12)
    void Intro(Graphics g, double t, double alpha)
    {
        if (alpha <= 0.001) return;
        double a = alpha;
        Sparkles(g, t, a * E.P(t, 6.8, 8), Pal.Pink);
        double lp = E.OutBack(E.P(t, 6.55, 7.35));
        float size = (float)(260 * (0.55 + 0.45 * lp));
        float cy = 410 - (float)(E.OutCubic(E.P(t, 10.9, 12.0)) * 30);
        // Glow ring behind the logo.
        double ring = E.P(t, 6.9, 8.4);
        if (ring > 0 && ring < 1)
            using (var pen = new Pen(Pal.A(Pal.Pink, a * 0.55 * (1 - ring)), 6))
            {
                float rr = (float)(150 + ring * 220);
                g.DrawEllipse(pen, W / 2f - rr, cy - rr, rr * 2, rr * 2);
            }
        G.Shadow(g, new RectangleF(W / 2f - size / 2, cy - size / 2, size, size), size * 0.22f, 30, 0.22 * a * E.C01(lp), 16);
        G.Image(g, logo, new RectangleF(W / 2f - size / 2, cy - size / 2, size, size), a * E.C01(E.P(t, 6.55, 6.9)));

        // Wordmark: rises in while a soft wipe reveals it left to right.
        string word = "ScreenVeil";
        float px = 124, total = G.TextWidth(word, G.Semi, px), x = W / 2f - total / 2;
        double wp = E.OutCubic(E.P(t, 7.0, 7.7));
        if (wp > 0.003)
        {
            var old = g.Clip;
            g.SetClip(new RectangleF(x - 20, 520, (float)((total + 40) * E.InOutCubic(E.P(t, 7.0, 7.6))) + 1, 220), CombineMode.Intersect);
            using (var br = new LinearGradientBrush(new RectangleF(x, 560, total, 140), Pal.A(Color.FromArgb(255, 0xD9, 0x6F, 0xA6), a * wp), Pal.A(Color.FromArgb(255, 0x8E, 0x6C, 0xE0), a * wp), 0f))
                G.Text(g, word, G.Semi, px, W / 2f, 640 + (float)((1 - wp) * 34), br, 0, 1);
            g.Clip = old;
        }
        double tp = E.OutCubic(E.P(t, 8.4, 9.1));
        G.Text(g, "A soft privacy curtain for your Windows screen", G.Light, 44, W / 2f, 760 + (float)((1 - tp) * 24), Pal.A(Pal.Text, a * tp), 0, 1);
    }

    // ------------------------------------------------------------------ 3. device (12 - 41.6)
    // The laptop's screen rectangle at a given time (zooms toward the chat for the cover part).
    RectangleF ScreenRect(double t)
    {
        double enter = E.OutCubic(E.P(t, T_DEVICE, T_DEVICE + 0.9));
        double zoomIn = E.InOutCubic(E.P(t, 28.5, 29.7));
        double zoomOut = E.InOutCubic(E.P(t, 40.6, 41.5));
        double s = E.Lerp(0.6, 0.66, enter) + 0.04 * zoomIn * (1 - zoomOut);
        float w = (float)(W * s), h = (float)(H * s);
        float cx = W / 2f + (float)(150 * zoomIn * (1 - zoomOut)), cy = 520 + (float)((1 - enter) * 60) + (float)(30 * zoomIn * (1 - zoomOut));
        return new RectangleF(cx - w / 2, cy - h / 2, w, h);
    }

    void Device(Graphics g, double t, double alpha)
    {
        if (alpha <= 0.001) return;
        var sr = ScreenRect(t);
        ComposeScreen(t);
        Laptop(g, sr, alpha);

        // Headline and caption change with each part.
        Headline(g, t, alpha, 12.3, 21.3, "Instant privacy", "Ctrl + Alt + H veils every display in a blink");
        Headline(g, t, alpha, 21.5, 28.3, "Disguise mode", "Shows your own wallpaper, like an empty desktop");
        Headline(g, t, alpha, 28.5, 36.3, "Cover any part", "Drag over a chat or an email, keep working on the rest");
        Headline(g, t, alpha, 36.5, 42.4, "Locked in place", "Only your shortcut can lift a cover");

        // Floating keys.
        float kx = sr.X + sr.Width / 2, ky = sr.Y + sr.Height / 2;
        Keys(g, t, alpha, new[] { "Ctrl", "Alt", "H" }, new[] { 12.88, 13.82, 14.58 }, 15.55, 14.75, kx, ky);
        Keys(g, t, alpha, new[] { "Ctrl", "Alt", "H" }, new[] { 17.76, 17.76, 17.76 }, 18.75, 18.05, kx, ky);
        Keys(g, t, alpha, new[] { "Ctrl", "Alt", "B" }, new[] { 30.2, 30.2, 30.2 }, 30.95, 30.45, kx, sr.Y + sr.Height * 0.2f);
        Keys(g, t, alpha, new[] { "Ctrl", "Alt", "B" }, new[] { 39.3, 39.3, 39.3 }, 40.5, 39.75, kx, ky);
    }

    /// <summary>The laptop around `screen`, whose display sits at `sr`.</summary>
    void Laptop(Graphics g, RectangleF sr, double alpha)
    {
        // Laptop body.
        float bez = sr.Width * 0.018f;
        var lid = new RectangleF(sr.X - bez, sr.Y - bez, sr.Width + bez * 2, sr.Height + bez * 2);
        G.Shadow(g, lid, 30, 40, 0.28 * alpha, 26);
        G.FillRR(g, lid, 26, Pal.A(Color.FromArgb(255, 0x2B, 0x22, 0x40), alpha));
        {
            float by = lid.Bottom - 4, bw = lid.Width * 1.12f, bx = lid.X - (bw - lid.Width) / 2;
            var baseRect = new RectangleF(bx, by, bw, 32);
            using (var p = G.RR(baseRect, 16))
            using (var br = new LinearGradientBrush(new RectangleF(bx, by - 1, bw, 34), Pal.A(Color.FromArgb(255, 0xEE, 0xE8, 0xF7), alpha), Pal.A(Color.FromArgb(255, 0xC4, 0xB9, 0xD8), alpha), 90f))
                g.FillPath(br, p);
            // The little notch for opening the lid.
            G.FillRR(g, new RectangleF(lid.X + lid.Width / 2 - 90, by, 180, 10), 5, Pal.A(Color.FromArgb(255, 0xD3, 0xC8, 0xE4), alpha));
        }
        using (var clip = G.RR(sr, 10))
        {
            var old = g.Clip;
            g.SetClip(clip, CombineMode.Intersect);
            var im = g.InterpolationMode;
            g.InterpolationMode = InterpolationMode.HighQualityBicubic;
            G.Image(g, screen, sr, alpha);
            g.InterpolationMode = im;
            g.Clip = old;
        }
    }

    void Headline(Graphics g, double t, double alpha, double a, double b, string title, string caption)
    {
        double p = E.Win(t, a, b, 0.6, 0.45) * alpha;
        if (p <= 0.003) return;
        double slide = 1 - E.OutCubic(E.P(t, a, a + 0.6));
        G.Text(g, title, G.Semi, 62, W / 2f, 92 + (float)(slide * 24), Pal.A(Pal.Text, p), 0, 1);
        double cp = E.Win(t, a + 0.25, b, 0.6, 0.45) * alpha;
        G.Text(g, caption, G.Regular, 32, W / 2f, 1012 + (float)((1 - E.OutCubic(E.P(t, a + 0.25, a + 0.85))) * 16), Pal.A(Pal.Muted, cp), 0, 1);
    }

    void Keys(Graphics g, double t, double alpha, string[] labels, double[] at, double end, double press, float cx, float cy)
    {
        double vis = 1 - E.InOutCubic(E.P(t, end - 0.3, end));
        if (t < at[0] - 0.01 || vis <= 0.003) return;
        float gap = 26, plus = 44;
        float[] widths = new float[labels.Length];
        float total = 0;
        for (int i = 0; i < labels.Length; i++) { widths[i] = Math.Max(130, G.TextWidth(labels[i], G.Semi, 52) + 70); total += widths[i]; }
        total += (labels.Length - 1) * (plus + gap * 2);
        // A soft glass plate behind the keys.
        double plate = E.OutCubic(E.P(t, at[0], at[0] + 0.35)) * vis * alpha;
        var pr = new RectangleF(cx - total / 2 - 46, cy - 102, total + 92, 204);
        G.Shadow(g, pr, 40, 30, 0.18 * plate, 14);
        G.FillRR(g, pr, 40, Pal.A(Color.FromArgb(215, 255, 255, 255), plate));
        double pressed = Math.Max(0, 1 - Math.Abs(t - press) / 0.12);
        float x = cx - total / 2;
        for (int i = 0; i < labels.Length; i++)
        {
            double kp = E.OutBack(E.P(t, at[i], at[i] + 0.38));
            double ka = E.C01(E.P(t, at[i], at[i] + 0.15)) * vis * alpha;
            if (ka > 0.003)
            {
                float s = (float)(0.5 + 0.5 * kp);
                float kw = widths[i] * s, kh = 128 * s, kxp = x + widths[i] / 2, dy = (float)(pressed * 8);
                var r = new RectangleF(kxp - kw / 2, cy - kh / 2 + dy, kw, kh);
                G.FillRR(g, new RectangleF(r.X, r.Y + 10 - dy, r.Width, r.Height), 24 * s, Pal.A(Color.FromArgb(255, 0xD8, 0xC9, 0xEC), ka));
                using (var br = new LinearGradientBrush(r, Pal.A(Color.White, ka), Pal.A(Color.FromArgb(255, 0xFB, 0xF6, 0xFF), ka), 90f))
                using (var p = G.RR(r, 24 * s))
                    g.FillPath(br, p);
                using (var pen = new Pen(Pal.A(Color.FromArgb(255, 0xE6, 0xD9, 0xF4), ka), 2))
                using (var p = G.RR(r, 24 * s))
                    g.DrawPath(pen, p);
                G.Text(g, labels[i], G.Semi, 52, kxp, cy + dy, Pal.A(pressed > 0.3 ? Pal.Pink : Pal.Text, ka), 0, s);
            }
            x += widths[i];
            if (i < labels.Length - 1)
            {
                double pa = E.C01(E.P(t, at[i + 1], at[i + 1] + 0.2)) * vis * alpha;
                G.Text(g, "+", G.Light, 60, x + gap + plus / 2, cy, Pal.A(Pal.Muted, pa), 0, 1);
                x += plus + gap * 2;
            }
        }
    }

    /// <summary>Draws what the laptop shows into `screen` (full 1920x1080).</summary>
    void ComposeScreen(double t)
    {
        using (var g = Graphics.FromImage(screen))
        {
            G.Quality(g);
            g.CompositingMode = CompositingMode.SourceCopy;
            g.DrawImageUnscaled(desktopNoDoc, 0, 0);
            g.CompositingMode = CompositingMode.SourceOver;

            // Typing in the notes while a cover is up.
            int chars = (int)(E.P(t, 33.5, 36.0) * Desktop.DocLine.Length);
            string typed = t < 33.5 ? "" : Desktop.DocLine.Substring(0, Math.Min(chars, Desktop.DocLine.Length));
            bool caret = t > 33.2 && t < 41.6 && ((int)(t * 2.2) % 2 == 0 || (t > 33.5 && t < 36.0));
            Desktop.DrawDoc(g, typed, caret);

            // 3a. Full blur, revealed like a curtain from the top, then lifted.
            double down = E.InOutCubic(E.P(t, 15.75, 16.7)), up = E.InOutCubic(E.P(t, 18.15, 19.05));
            if (down > 0 && up < 1) CurtainVertical(g, blurred, down, up);
            double hint = E.Win(t, 16.8, 17.9, 0.4, 0.4);
            if (hint > 0.01)
            {
                var r = new RectangleF(W / 2f - 260, H - 150, 520, 64);
                G.FillRR(g, r, 32, Pal.A(Color.FromArgb(210, 0x3B, 0x2E, 0x58), hint));
                G.Text(g, "Press Ctrl + Alt + H to unveil", G.Regular, 24, W / 2f, r.Y + 32, Pal.A(Color.White, hint), 0, 1);
            }

            // 3b. Laptop wallpaper: sweeps in from the left, then back out.
            double sweepIn = E.InOutCubic(E.P(t, 23.9, 24.8)), sweepOut = E.InOutCubic(E.P(t, 27.7, 28.4));
            if (sweepIn > 0 && sweepOut < 1) CurtainHorizontal(g, empty, sweepIn, sweepOut);
            double chip = E.Win(t, 24.8, 27.6, 0.45, 0.35);
            if (chip > 0.01)
            {
                var r = new RectangleF(W / 2f - 200, 70 + (float)((1 - E.OutCubic(E.P(t, 24.8, 25.3))) * -20), 400, 70);
                G.Shadow(g, r, 35, 18, 0.2 * chip, 8);
                G.FillRR(g, r, 35, Pal.A(Color.White, chip * 0.95));
                G.Text(g, "Laptop wallpaper", G.Semi, 30, W / 2f, r.Y + 35, Pal.A(Pal.Text, chip), 0, 1);
            }

            // 3c. Choosing an area, then the cover.
            var start = new PointF(Desktop.Chat.X - 10, Desktop.Chat.Y - 8);
            var stop = new PointF(Desktop.Chat.Right + 12, Desktop.Chat.Bottom + 10);
            double dim = E.Win(t, 30.45, 32.55, 0.25, 0.25);
            double drag = E.InOutCubic(E.P(t, 30.8, 32.3));
            var sel = new RectangleF(start.X, start.Y, (float)((stop.X - start.X) * drag), (float)((stop.Y - start.Y) * drag));
            if (dim > 0.01) Chooser(g, sel, dim, t > 30.8);

            double coverIn = E.OutCubic(E.P(t, 32.35, 32.9)), coverOut = E.InOutCubic(E.P(t, 40.05, 40.75));
            if (coverIn > 0 && coverOut < 1)
            {
                double shake = t > 38.05 && t < 39.1 ? Math.Sin((t - 38.05) * 40) * 7 * Math.Exp(-(t - 38.05) * 3.5) : 0;
                var cr = new RectangleF(start.X + (float)shake, start.Y, stop.X - start.X, stop.Y - start.Y);
                float grow = (float)((1 - coverIn) * 0.04 + coverOut * 0.03);
                var dr = new RectangleF(cr.X - cr.Width * grow / 2, cr.Y - cr.Height * grow / 2, cr.Width * (1 + grow), cr.Height * (1 + grow));
                double ca = coverIn * (1 - coverOut);
                G.Image(g, blurred, dr, new RectangleF(cr.X - (float)shake, cr.Y, cr.Width, cr.Height), ca);
                // Frosted-glass tint so the cover reads as a soft pastel patch.
                using (var br = new LinearGradientBrush(dr, Pal.A(Color.FromArgb(70, 0xE9, 0xA6, 0xCF), ca), Pal.A(Color.FromArgb(80, 0xB7, 0x9C, 0xF2), ca), 60f))
                    g.FillRectangle(br, dr);
                using (var pen = new Pen(Pal.A(Color.White, 0.55 * ca), 2)) g.DrawRectangle(pen, dr.X, dr.Y, dr.Width, dr.Height);
                double flash = Math.Max(0, 1 - E.P(t, 32.35, 32.85));
                if (flash > 0 && coverOut <= 0) using (var b = new SolidBrush(Pal.A(Color.White, 0.5 * flash))) g.FillRectangle(b, dr);

                // The lock badge.
                double lk = E.OutBack(E.P(t, 37.55, 38.0)) * (1 - coverOut);
                if (lk > 0.01) LockBadge(g, cr.X + cr.Width / 2, cr.Y + cr.Height / 2, (float)(70 * lk), E.C01(lk));
            }

            // The mouse pointer.
            PointF? cursor = Cursor(t, start, stop);
            if (cursor.HasValue) DrawCursor(g, cursor.Value.X, cursor.Value.Y, 1.7f);
        }
    }

    PointF? Cursor(double t, PointF start, PointF stop)
    {
        var far = new PointF(980, 760);
        var docPos = new PointF(Desktop.Doc.X + 560, Desktop.Doc.Y + 140);
        var coverMid = new PointF(Desktop.Chat.X + 300, Desktop.Chat.Y + 380);
        if (t >= 29.4 && t < 33.7)
        {
            if (t < 30.6) return LerpP(far, start, E.InOutCubic(E.P(t, 29.4, 30.6)));
            if (t < 32.35) return LerpP(start, stop, E.InOutCubic(E.P(t, 30.8, 32.3)));
            return LerpP(stop, docPos, E.InOutCubic(E.P(t, 32.7, 33.4)));
        }
        if (t >= 37.8 && t < 39.6)
        {
            var from = new PointF(coverMid.X + 520, coverMid.Y + 160);
            if (t < 38.05) return LerpP(from, coverMid, E.InOutCubic(E.P(t, 37.8, 38.05)));
            return LerpP(coverMid, new PointF(coverMid.X + 260, coverMid.Y + 120), E.InOutCubic(E.P(t, 38.1, 38.9)));
        }
        return null;
    }

    static PointF LerpP(PointF a, PointF b, double p) { return new PointF((float)E.Lerp(a.X, b.X, p), (float)E.Lerp(a.Y, b.Y, p)); }

    void CurtainVertical(Graphics g, Bitmap img, double down, double up)
    {
        // Visible band: from the top down to `down`, minus what `up` has lifted from the bottom.
        float edge = 90;
        float hardEnd = Math.Max(0, (float)(H * down * (1 - up)) - edge);
        if (hardEnd > 0) G.Image(g, img, new RectangleF(0, 0, W, hardEnd), new RectangleF(0, 0, W, hardEnd), 1);
        int strips = 15;
        for (int i = 0; i < strips; i++)
        {
            float y0 = hardEnd + edge * i / strips, y1 = hardEnd + edge * (i + 1) / strips;
            if (y0 >= H) break;
            double a = 1 - (i + 0.5) / strips;
            G.Image(g, img, new RectangleF(0, y0, W, y1 - y0), new RectangleF(0, y0, W, y1 - y0), a);
        }
    }

    void CurtainHorizontal(Graphics g, Bitmap img, double sweepIn, double sweepOut)
    {
        float edge = 120;
        float right = (float)((W + edge) * sweepIn), left = (float)((W + edge) * sweepOut);
        float hardL = left, hardR = right - edge;
        if (hardR > hardL) G.Image(g, img, new RectangleF(hardL, 0, hardR - hardL, H), new RectangleF(hardL, 0, hardR - hardL, H), 1);
        int strips = 16;
        for (int i = 0; i < strips; i++)
        {
            float x0 = Math.Max(left, hardR + edge * i / strips), x1 = hardR + edge * (i + 1) / strips;
            if (x1 <= x0) continue;
            double a = 1 - (i + 0.5) / strips;
            G.Image(g, img, new RectangleF(x0, 0, x1 - x0, H), new RectangleF(x0, 0, x1 - x0, H), a);
        }
        if (sweepOut > 0)
        {
            // Soft trailing edge as the wallpaper slides away.
            for (int i = 0; i < strips; i++)
            {
                float x0 = left - edge + edge * i / strips, x1 = left - edge + edge * (i + 1) / strips;
                if (x1 <= 0 || x0 >= hardR) continue;
                double a = (i + 0.5) / strips;
                G.Image(g, img, new RectangleF(Math.Max(0, x0), 0, x1 - Math.Max(0, x0), H), new RectangleF(Math.Max(0, x0), 0, x1 - Math.Max(0, x0), H), a);
            }
        }
    }

    const string ChooserHint = "Drag over the part of the screen you want to cover   ·   Esc to cancel";

    void Chooser(Graphics g, RectangleF sel, double a, bool dragging, string hint = ChooserHint)
    {
        var dimColor = Pal.A(Color.FromArgb(150, 0x2A, 0x1F, 0x45), a);
        using (var region = new Region(new RectangleF(0, 0, W, H)))
        {
            if (dragging && sel.Width > 1) region.Exclude(sel);
            using (var b = new SolidBrush(dimColor)) g.FillRegion(b, region);
        }
        float pw = Math.Max(1040, G.TextWidth(hint, G.Regular, 24) + 80);
        var pill = new RectangleF(W / 2f - pw / 2, 40, pw, 60);
        G.FillRR(g, pill, 30, Pal.A(Color.FromArgb(235, 0x2A, 0x1F, 0x45), a));
        G.Text(g, hint, G.Regular, 24, W / 2f, pill.Y + 30, Pal.A(Color.White, a), 0, 1);
        if (dragging && sel.Width > 2)
        {
            using (var pen = new Pen(Pal.A(Color.FromArgb(255, 0xF4, 0x9A, 0xC1), a), 4)) g.DrawRectangle(pen, sel.X - 2, sel.Y - 2, sel.Width + 4, sel.Height + 4);
            string size = string.Format("{0} × {1}", (int)sel.Width, (int)sel.Height);
            var lr = new RectangleF(sel.Right - 150, sel.Bottom + 12, 150, 40);
            G.FillRR(g, lr, 20, Pal.A(Color.FromArgb(235, 0x2A, 0x1F, 0x45), a));
            G.Text(g, size, G.Regular, 20, lr.X + lr.Width / 2, lr.Y + 20, Pal.A(Color.White, a), 0, 1);
        }
    }

    void LockBadge(Graphics g, float cx, float cy, float r, double a)
    {
        G.Shadow(g, new RectangleF(cx - r, cy - r, r * 2, r * 2), r, 20, 0.25 * a, 10);
        using (var br = new LinearGradientBrush(new RectangleF(cx - r, cy - r, r * 2, r * 2), Pal.A(Pal.Pink, a), Pal.A(Pal.Lav, a), 45f))
            g.FillEllipse(br, cx - r, cy - r, r * 2, r * 2);
        float bw = r * 0.9f, bh = r * 0.72f;
        G.FillRR(g, new RectangleF(cx - bw / 2, cy - bh * 0.15f, bw, bh), r * 0.12f, Pal.A(Color.White, a));
        using (var pen = new Pen(Pal.A(Color.White, a), r * 0.13f))
            g.DrawArc(pen, cx - bw * 0.3f, cy - bh * 0.85f, bw * 0.6f, bh * 1.2f, 180, 180);
        using (var b = new SolidBrush(Pal.A(Pal.Pink, a))) g.FillEllipse(b, cx - r * 0.09f, cy + bh * 0.12f, r * 0.18f, r * 0.18f);
    }

    void DrawCursor(Graphics g, float x, float y, float s)
    {
        var pts = new[] { new PointF(0, 0), new PointF(0, 26), new PointF(6.5f, 20), new PointF(10.5f, 29.5f), new PointF(14.5f, 27.8f), new PointF(10.6f, 18.6f), new PointF(19, 18.6f) };
        for (int i = 0; i < pts.Length; i++) pts[i] = new PointF(x + pts[i].X * s, y + pts[i].Y * s);
        using (var p = new GraphicsPath())
        {
            p.AddPolygon(pts);
            using (var sh = new GraphicsPath())
            {
                sh.AddPolygon(pts);
                using (var m = new Matrix()) { m.Translate(2, 4); sh.Transform(m); }
                using (var b = new SolidBrush(Color.FromArgb(60, 30, 20, 50))) g.FillPath(b, sh);
            }
            g.FillPath(Brushes.White, p);
            using (var pen = new Pen(Color.FromArgb(255, 30, 24, 40), 1.6f)) { pen.LineJoin = LineJoin.Round; g.DrawPath(pen, p); }
        }
    }

    // ------------------------------------------------------------------ window cover clip (README GIF)
    // A short loop on its own: click a window, its cover follows it, and other windows stay in front.
    public const double WindowDuration = 8.6;
    static readonly PointF ChatMove = new PointF(1060, 30);

    public Bitmap WindowFrame(double t)
    {
        using (var g = Graphics.FromImage(frame))
        {
            G.Quality(g);
            PastelBackground(g, t + 20);
            float s = 0.66f, w = W * s, h = H * s;
            var sr = new RectangleF(W / 2f - w / 2, 520 - h / 2, w, h);
            ComposeWindowScreen(t);
            Laptop(g, sr, 1);
            Headline(g, t, 1, -10, 100, "Cover a window", "Click a window: its cover follows it wherever it goes");
            Keys(g, t, 1, new[] { "Ctrl", "Alt", "B" }, new[] { 0.55, 0.55, 0.55 }, 1.55, 0.8, sr.X + sr.Width / 2, sr.Y + sr.Height * 0.62f);
        }
        return frame;
    }

    void ComposeWindowScreen(double t)
    {
        using (var g = Graphics.FromImage(screen))
        {
            G.Quality(g);
            g.CompositingMode = CompositingMode.SourceCopy;
            g.DrawImageUnscaled(wallpaper, 0, 0);
            g.CompositingMode = CompositingMode.SourceOver;
            Desktop.DrawDoc(g, "", false);

            // The mail comes to the front when it is clicked, in front of the covered chat.
            double mailFront = E.OutCubic(E.P(t, 5.75, 5.95)) * (1 - E.InOutCubic(E.P(t, 7.55, 8.0)));
            if (mailFront < 1) Desktop.DrawMail(g);

            // The chat glides to the right, and its cover goes with it.
            double move = E.InOutCubic(E.P(t, 3.3, 4.5)) * (1 - E.InOutCubic(E.P(t, 7.75, 8.45)));
            float dx = (float)(ChatMove.X * move), dy = (float)(ChatMove.Y * move);
            g.TranslateTransform(dx, dy);
            Desktop.DrawChat(g);
            g.ResetTransform();

            double coverIn = E.OutCubic(E.P(t, 2.55, 3.0)), coverOut = E.InOutCubic(E.P(t, 7.75, 8.2));
            if (coverIn > 0 && coverOut < 1)
            {
                var src = Desktop.Chat;
                var cr = new RectangleF(src.X + dx, src.Y + dy, src.Width, src.Height);
                float grow = (float)((1 - coverIn) * 0.04);
                var dr = new RectangleF(cr.X - cr.Width * grow / 2, cr.Y - cr.Height * grow / 2, cr.Width * (1 + grow), cr.Height * (1 + grow));
                double ca = coverIn * (1 - coverOut);
                G.Image(g, blurred, dr, src, ca);
                using (var br = new LinearGradientBrush(dr, Pal.A(Color.FromArgb(70, 0xE9, 0xA6, 0xCF), ca), Pal.A(Color.FromArgb(80, 0xB7, 0x9C, 0xF2), ca), 60f))
                    g.FillRectangle(br, dr);
                using (var pen = new Pen(Pal.A(Color.White, 0.55 * ca), 2)) g.DrawRectangle(pen, dr.X, dr.Y, dr.Width, dr.Height);
                double flash = Math.Max(0, 1 - E.P(t, 2.55, 3.05));
                if (flash > 0) using (var b = new SolidBrush(Pal.A(Color.White, 0.5 * flash))) g.FillRectangle(b, dr);
            }

            if (mailFront > 0)
            {
                using (var layer = new Bitmap(W, H, PixelFormat.Format32bppPArgb))
                {
                    using (var lg = Graphics.FromImage(layer)) { G.Quality(lg); Desktop.DrawMail(lg); }
                    G.Image(g, layer, new RectangleF(0, 0, W, H), mailFront);
                }
            }
            Desktop.Taskbar(g);

            // Choosing: the dimmed layer with its hint, then a click on the chat.
            double dim = E.Win(t, 1.3, 2.6, 0.25, 0.2);
            if (dim > 0.01) Chooser(g, RectangleF.Empty, dim, false, "Drag over the part of the screen you want to cover   ·   Click a window to cover it wherever it goes   ·   Esc to cancel");

            var far = new PointF(1010, 800);
            var onChat = new PointF(Desktop.Chat.X + 330, Desktop.Chat.Y + 430);
            var onMail = new PointF(Desktop.Mail.X + 170, Desktop.Mail.Y + 250);
            PointF cursor;
            if (t < 1.45) cursor = far;
            else if (t < 2.4) cursor = LerpP(far, onChat, E.InOutCubic(E.P(t, 1.45, 2.3)));
            else if (t < 4.9) cursor = LerpP(onChat, far, E.InOutCubic(E.P(t, 2.8, 3.4)));
            else if (t < 7.6) cursor = LerpP(far, onMail, E.InOutCubic(E.P(t, 4.9, 5.6)));
            else cursor = LerpP(onMail, far, E.InOutCubic(E.P(t, 7.6, 8.4)));
            Ripple(g, t, 2.35, onChat);
            Ripple(g, t, 5.7, onMail);
            DrawCursor(g, cursor.X, cursor.Y, 1.7f);
        }
    }

    void Ripple(Graphics g, double t, double at, PointF p)
    {
        double k = E.P(t, at, at + 0.5);
        if (k <= 0 || k >= 1) return;
        float r = (float)(14 + 46 * E.OutCubic(k));
        using (var pen = new Pen(Pal.A(Pal.Pink, 0.9 * (1 - k)), 5)) g.DrawEllipse(pen, p.X - r, p.Y - r, r * 2, r * 2);
    }

    // ------------------------------------------------------------------ 4. features (41.6 - 49.8)
    void Features(Graphics g, double t)
    {
        double enter = E.InOutCubic(E.P(t, T_FEATURES, T_FEATURES + 0.7));
        double leave = 1 - E.InOutCubic(E.P(t, T_OFFLINE - 0.5, T_OFFLINE));
        double a = enter * leave;
        Sparkles(g, t, a * 0.7, Pal.Lav);
        G.Text(g, "Peace of mind, built in", G.Semi, 64, W / 2f, 170 + (float)((1 - enter) * 30), Pal.A(Pal.Text, a), 0, 1);
        Card(g, t, a, 0, 42.35, "Panic veil", "One key hides everything,", "instantly");
        Card(g, t, a, 1, 43.75, "Auto-Veil", "Covers your screen when", "you step away");
        Card(g, t, a, 2, 46.75, "PIN to close", "Only you can quit", "ScreenVeil");
    }

    void Card(Graphics g, double t, double a, int i, double at, string title, string l1, string l2)
    {
        double p = E.OutCubic(E.P(t, at, at + 0.7)) * a;
        if (p <= 0.003) return;
        float cw = 500, ch = 470, gap = 60;
        float x = W / 2f - (cw * 3 + gap * 2) / 2 + i * (cw + gap);
        float y = 300 + (float)((1 - E.OutCubic(E.P(t, at, at + 0.7))) * 90);
        double hover = Math.Sin((t - at) * 1.3 + i) * 5;
        var r = new RectangleF(x, y + (float)hover, cw, ch);
        G.Shadow(g, r, 40, 34, 0.2 * p, 18);
        G.FillRR(g, r, 40, Pal.A(Color.FromArgb(242, 255, 255, 255), p));
        float icx = x + cw / 2, icy = r.Y + 140, ir = 78;
        double ip = E.OutBack(E.P(t, at + 0.15, at + 0.65));
        float s = (float)(0.6 + 0.4 * ip);
        using (var br = new LinearGradientBrush(new RectangleF(icx - ir, icy - ir, ir * 2, ir * 2), Pal.A(Pal.Pink, p), Pal.A(Pal.Lav, p), 45f))
            g.FillEllipse(br, icx - ir * s, icy - ir * s, ir * 2 * s, ir * 2 * s);
        if (i == 0) Bolt(g, icx, icy, 46 * s, p);
        else if (i == 1) Clock(g, icx, icy, 40 * s, p, t);
        if (i == 2)
        {
            float lr = 58 * s, bw = lr * 0.9f, bh = lr * 0.72f;
            G.FillRR(g, new RectangleF(icx - bw / 2, icy - bh * 0.15f, bw, bh), lr * 0.12f, Pal.A(Color.White, p));
            using (var pen = new Pen(Pal.A(Color.White, p), lr * 0.13f)) g.DrawArc(pen, icx - bw * 0.3f, icy - bh * 0.85f, bw * 0.6f, bh * 1.2f, 180, 180);
            for (int d = 0; d < 3; d++)
                using (var b = new SolidBrush(Pal.A(Pal.Pink, p))) g.FillEllipse(b, icx - 18 + d * 15, icy + bh * 0.25f, 8, 8);
        }
        G.Text(g, title, G.Semi, 46, icx, r.Y + 290, Pal.A(Pal.Text, p), 0, 1);
        G.Text(g, l1, G.Regular, 29, icx, r.Y + 360, Pal.A(Pal.Muted, p), 0, 1);
        G.Text(g, l2, G.Regular, 29, icx, r.Y + 400, Pal.A(Pal.Muted, p), 0, 1);
    }

    void Bolt(Graphics g, float cx, float cy, float r, double a)
    {
        var pts = new[] { new PointF(0.15f, -1f), new PointF(-0.55f, 0.12f), new PointF(-0.05f, 0.12f), new PointF(-0.2f, 1f), new PointF(0.55f, -0.18f), new PointF(0.05f, -0.18f) };
        for (int i = 0; i < pts.Length; i++) pts[i] = new PointF(cx + pts[i].X * r, cy + pts[i].Y * r);
        using (var b = new SolidBrush(Pal.A(Color.White, a))) g.FillPolygon(b, pts);
    }

    void Clock(Graphics g, float cx, float cy, float r, double a, double t)
    {
        using (var pen = new Pen(Pal.A(Color.White, a), r * 0.16f)) g.DrawEllipse(pen, cx - r, cy - r, r * 2, r * 2);
        double ang = (t - 43.75) * 2.2 - Math.PI / 2;
        using (var pen = new Pen(Pal.A(Color.White, a), r * 0.14f))
        {
            pen.StartCap = LineCap.Round; pen.EndCap = LineCap.Round;
            g.DrawLine(pen, cx, cy, cx + (float)Math.Cos(ang) * r * 0.65f, cy + (float)Math.Sin(ang) * r * 0.65f);
            g.DrawLine(pen, cx, cy, cx + r * 0.42f, cy);
        }
    }

    // ------------------------------------------------------------------ 5. offline (49.8 - 55.6)
    void Offline(Graphics g, double t)
    {
        double enter = E.OutCubic(E.P(t, T_OFFLINE, T_OFFLINE + 0.7));
        double leave = 1 - E.InOutCubic(E.P(t, T_OUTRO - 0.5, T_OUTRO));
        double a = enter * leave;
        Sparkles(g, t, a * 0.8, Pal.Pink);
        // A big shield behind the headline.
        float sh = (float)(E.OutBack(E.P(t, 49.9, 50.7)) * 1.0);
        using (var p = new GraphicsPath())
        {
            float cx = W / 2f, cy = 420, s = 330 * sh;
            p.AddBezier(cx, cy - s, cx + s * 0.5f, cy - s * 0.7f, cx + s * 0.85f, cy - s * 0.75f, cx + s * 0.85f, cy - s * 0.75f);
            p.AddBezier(cx + s * 0.85f, cy - s * 0.75f, cx + s * 0.9f, cy + s * 0.2f, cx + s * 0.4f, cy + s * 0.75f, cx, cy + s);
            p.AddBezier(cx, cy + s, cx - s * 0.4f, cy + s * 0.75f, cx - s * 0.9f, cy + s * 0.2f, cx - s * 0.85f, cy - s * 0.75f);
            p.AddBezier(cx - s * 0.85f, cy - s * 0.75f, cx - s * 0.85f, cy - s * 0.75f, cx - s * 0.5f, cy - s * 0.7f, cx, cy - s);
            p.CloseFigure();
            if (sh > 0.01) using (var b = new SolidBrush(Pal.A(Color.FromArgb(70, 0xD9, 0xC6, 0xF6), a))) g.FillPath(b, p);
        }
        double hp = E.OutCubic(E.P(t, 50.9, 51.6)) * leave;
        using (var br = new LinearGradientBrush(new RectangleF(W / 2f - 520, 300, 1040, 200), Pal.A(Color.FromArgb(255, 0xD9, 0x6F, 0xA6), hp), Pal.A(Color.FromArgb(255, 0x8E, 0x6C, 0xE0), hp), 0f))
            G.Text(g, "100% offline", G.Semi, 160, W / 2f, 410 + (float)((1 - hp) * 40), br, 0, (float)(0.92 + 0.08 * E.OutBack(E.P(t, 50.9, 51.6))));
        string[] chips = { "No account", "No tracking", "Nothing leaves your PC" };
        double[] at = { 52.45, 53.6, 54.3 };
        float gap = 44, rowW = gap * (chips.Length - 1);
        var widths = new float[chips.Length];
        for (int i = 0; i < chips.Length; i++) { widths[i] = G.TextWidth(chips[i], G.Semi, 36) + 96; rowW += widths[i]; }
        float x = W / 2f - rowW / 2;
        for (int i = 0; i < chips.Length; i++)
        {
            Chip(g, t, a, at[i], chips[i], x + widths[i] / 2, widths[i]);
            x += widths[i] + gap;
        }
    }

    void Chip(Graphics g, double t, double a, double at, string text, float cx, float w)
    {
        double p = E.OutBack(E.P(t, at, at + 0.45));
        double al = E.C01(E.P(t, at, at + 0.2)) * a;
        if (al <= 0.003) return;
        float h = 84;
        float s = (float)(0.6 + 0.4 * p);
        var r = new RectangleF(cx - w * s / 2, 660 - h * s / 2, w * s, h * s);
        G.Shadow(g, r, h * s / 2, 18, 0.16 * al, 8);
        G.FillRR(g, r, h * s / 2, Pal.A(Color.White, al));
        using (var b = new SolidBrush(Pal.A(Pal.Pink, al))) g.FillEllipse(b, r.X + 30 * s, r.Y + h * s / 2 - 9 * s, 18 * s, 18 * s);
        G.Text(g, text, G.Semi, 36, cx + 14 * s, 660, Pal.A(Pal.Text, al), 0, s);
    }

    // ------------------------------------------------------------------ 6. outro (55.6 - 64)
    void Outro(Graphics g, double t)
    {
        double enter = E.OutCubic(E.P(t, T_OUTRO, T_OUTRO + 0.8));
        Sparkles(g, t, enter, Pal.Pink);
        double lp = E.OutBack(E.P(t, T_OUTRO + 0.1, T_OUTRO + 0.9));
        float size = (float)(220 * (0.6 + 0.4 * lp));
        float cy = 360;
        double breathe = 1 + 0.015 * Math.Sin((t - T_OUTRO) * 2.2);
        size *= (float)breathe;
        G.Shadow(g, new RectangleF(W / 2f - size / 2, cy - size / 2, size, size), size * 0.22f, 30, 0.22 * E.C01(lp), 16);
        G.Image(g, logo, new RectangleF(W / 2f - size / 2, cy - size / 2, size, size), E.C01(E.P(t, T_OUTRO + 0.1, T_OUTRO + 0.4)));
        double wp = E.OutCubic(E.P(t, 56.1, 56.8));
        using (var br = new LinearGradientBrush(new RectangleF(W / 2f - 400, 500, 800, 140), Pal.A(Color.FromArgb(255, 0xD9, 0x6F, 0xA6), wp), Pal.A(Color.FromArgb(255, 0x8E, 0x6C, 0xE0), wp), 0f))
            G.Text(g, "ScreenVeil", G.Semi, 120, W / 2f, 575 + (float)((1 - wp) * 30), br, 0, 1);

        string[] words = { "Your screen.", "Your space.", "Your privacy." };
        double[] at = { 57.3, 58.5, 59.72 };
        float px = 54, gap = 30, total = 0;
        float[] widths = new float[3];
        for (int i = 0; i < 3; i++) { widths[i] = G.TextWidth(words[i], i == 2 ? G.Semi : G.Light, px); total += widths[i]; }
        total += gap * 2;
        float x = W / 2f - total / 2;
        for (int i = 0; i < 3; i++)
        {
            double p = E.OutCubic(E.P(t, at[i], at[i] + 0.55));
            G.Text(g, words[i], i == 2 ? G.Semi : G.Light, px, x, 712 + (float)((1 - p) * 26), Pal.A(i == 2 ? Pal.Pink : Pal.Text, p), -1, 1);
            x += widths[i] + gap;
        }
        double fp = E.OutCubic(E.P(t, 60.6, 61.3));
        G.Text(g, "For Windows 10 & 11", G.Regular, 32, W / 2f, 830 + (float)((1 - fp) * 16), Pal.A(Pal.Muted, fp), 0, 1);
    }

    // ------------------------------------------------------------------ output
    static byte[] Bytes(Bitmap bmp, byte[] buffer)
    {
        var data = bmp.LockBits(new Rectangle(0, 0, bmp.Width, bmp.Height), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        if (buffer == null) buffer = new byte[data.Stride * bmp.Height];
        Marshal.Copy(data.Scan0, buffer, 0, buffer.Length);
        bmp.UnlockBits(data);
        return buffer;
    }

    static int Main(string[] args)
    {
        string root = Path.GetFullPath(Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "..", ".."));
        var r = new Renderer(root);
        if (args.Length >= 2 && args[0] == "stills")
        {
            Directory.CreateDirectory(args[1]);
            for (int i = 2; i < args.Length; i++)
            {
                double t = double.Parse(args[i], CultureInfo.InvariantCulture);
                using (var copy = new Bitmap(r.Frame(t))) copy.Save(Path.Combine(args[1], string.Format(CultureInfo.InvariantCulture, "t{0:00.00}.png", t)), ImageFormat.Png);
            }
            return 0;
        }
        if (args.Length >= 3 && args[0] == "video")
        {
            var psi = new ProcessStartInfo(args[1], string.Format(CultureInfo.InvariantCulture,
                "-y -hide_banner -loglevel warning -f rawvideo -pix_fmt bgra -s {0}x{1} -r {2} -i - -c:v libx264 -preset slow -crf 16 -tune animation -pix_fmt yuv420p -movflags +faststart \"{3}\"", W, H, FPS, args[2]));
            psi.UseShellExecute = false;
            psi.RedirectStandardInput = true;
            // .NET Framework opens the redirected stdin with Console.InputEncoding, whose UTF-8
            // byte-order mark (3 bytes) would shift every pixel. Use an encoding without one.
            Console.InputEncoding = new System.Text.UTF8Encoding(false);
            var ff = Process.Start(psi);
            var stdin = ff.StandardInput.BaseStream;
            // Optional frame range [first, end) so several processes can render parts in parallel.
            int first = args.Length >= 5 ? int.Parse(args[3]) : 0;
            int frames = args.Length >= 5 ? int.Parse(args[4]) : (int)(Duration * FPS);
            byte[] buffer = null;
            var clock = Stopwatch.StartNew();
            for (int f = first; f < frames; f++)
            {
                buffer = Bytes(r.Frame(f / (double)FPS), buffer);
                stdin.Write(buffer, 0, buffer.Length);
                if ((f - first) % 120 == 0) Console.WriteLine("frame {0}/{1}  ({2:0}s elapsed)", f, frames, clock.Elapsed.TotalSeconds);
            }
            stdin.Close();
            ff.WaitForExit();
            Console.WriteLine("done in {0:0}s, ffmpeg exit {1}", clock.Elapsed.TotalSeconds, ff.ExitCode);
            return ff.ExitCode;
        }
        if (args.Length >= 3 && args[0] == "window")
        {
            // The window-cover loop for the README, at 30 fps.
            var psi = new ProcessStartInfo(args[1], string.Format(CultureInfo.InvariantCulture,
                "-y -hide_banner -loglevel warning -f rawvideo -pix_fmt bgra -s {0}x{1} -r 30 -i - -c:v libx264 -preset slow -crf 14 -tune animation -pix_fmt yuv420p \"{2}\"", W, H, args[2]));
            psi.UseShellExecute = false;
            psi.RedirectStandardInput = true;
            Console.InputEncoding = new System.Text.UTF8Encoding(false);
            var ff = Process.Start(psi);
            var stdin = ff.StandardInput.BaseStream;
            byte[] buffer = null;
            int frames = (int)(WindowDuration * 30);
            for (int f = 0; f < frames; f++)
            {
                buffer = Bytes(r.WindowFrame(f / 30.0), buffer);
                stdin.Write(buffer, 0, buffer.Length);
            }
            stdin.Close();
            ff.WaitForExit();
            return ff.ExitCode;
        }
        if (args.Length >= 2 && args[0] == "windowstills")
        {
            Directory.CreateDirectory(args[1]);
            for (int i = 2; i < args.Length; i++)
            {
                double t = double.Parse(args[i], CultureInfo.InvariantCulture);
                using (var copy = new Bitmap(r.WindowFrame(t))) copy.Save(Path.Combine(args[1], string.Format(CultureInfo.InvariantCulture, "w{0:00.00}.png", t)), ImageFormat.Png);
            }
            return 0;
        }
        Console.WriteLine("usage: render video <ffmpeg> <out.mp4> | render stills <dir> <t...> | render window <ffmpeg> <out.mp4> | render windowstills <dir> <t...>");
        return 2;
    }
}
