// Original soundtrack for the ScreenVeil promo, synthesized from scratch (no samples, no
// copyrighted material). Writes a 48 kHz stereo 16-bit WAV.
//
//   music.exe <out.wav>
//
// Dreamy pastel pop in D major, 100 BPM: a mysterious opening, a riser into the logo, a light
// groove for the feature tour, and a warm final chord. Sound effects are placed on the video's
// key moments (blur, sweep, cover, lock, card pops).

using System;
using System.Collections.Generic;
using System.IO;

class Music
{
    const int SR = 48000;
    const double Duration = 64.0;
    const double Beat = 0.6, Bar = 2.4;
    static readonly int N = (int)(SR * Duration);
    static float[] L = new float[N], R = new float[N];        // dry
    static float[] RvL = new float[N], RvR = new float[N];    // reverb send
    static readonly Random Rng = new Random(42);

    static double Midi(double n) { return 440.0 * Math.Pow(2, (n - 69) / 12.0); }
    static double Clamp(double x, double a, double b) { return x < a ? a : (x > b ? b : x); }
    static double Smooth(double t, double a, double b) { double x = Clamp((t - a) / (b - a), 0, 1); return x * x * (3 - 2 * x); }

    static void Add(int i, double l, double r, double send)
    {
        if (i < 0 || i >= N) return;
        L[i] += (float)l; R[i] += (float)r;
        RvL[i] += (float)(l * send); RvR[i] += (float)(r * send);
    }

    // ---------------------------------------------------------------- instruments

    /// <summary>Warm pad: detuned polyBLEP saws through a gentle low-pass, slow attack and release.</summary>
    static void Pad(double start, double len, int[] notes, double gain, Func<double, double> cutoffAt, double pan)
    {
        int s0 = (int)(start * SR), count = (int)((len + 1.6) * SR);
        foreach (int note in notes)
        {
            double[] detune = { -0.09, 0.0, 0.1 };
            foreach (double d in detune)
            {
                double f = Midi(note + d), phase = Rng.NextDouble(), lp1 = 0, lp2 = 0;
                double side = d * 4 * pan;
                for (int k = 0; k < count; k++)
                {
                    int i = s0 + k; if (i >= N) break;
                    double t = k / (double)SR;
                    double env = Smooth(t, 0, 0.9) * (1 - Smooth(t, len, len + 1.5));
                    phase += f / SR; if (phase >= 1) phase -= 1;
                    double saw = 2 * phase - 1 - PolyBlep(phase, f / SR);
                    double c = cutoffAt(start + t);
                    double a = 1 - Math.Exp(-2 * Math.PI * c / SR);
                    lp1 += a * (saw - lp1); lp2 += a * (lp1 - lp2);
                    double v = lp2 * env * gain;
                    Add(i, v * (1 - side), v * (1 + side), 0.55);
                }
            }
        }
    }

    static double PolyBlep(double t, double dt)
    {
        if (t < dt) { t /= dt; return t + t - t * t - 1; }
        if (t > 1 - dt) { t = (t - 1) / dt; return t * t + t + t + 1; }
        return 0;
    }

    /// <summary>Soft sub bass: sine plus a little second harmonic.</summary>
    static void Bass(double start, double len, int note, double gain)
    {
        int s0 = (int)(start * SR), count = (int)((len + 0.2) * SR);
        double f = Midi(note), ph = 0;
        for (int k = 0; k < count; k++)
        {
            int i = s0 + k; if (i >= N) break;
            double t = k / (double)SR;
            double env = Smooth(t, 0, 0.02) * (1 - Smooth(t, len - 0.1, len + 0.15)) * (0.75 + 0.25 * Math.Exp(-t * 3));
            ph += 2 * Math.PI * f / SR;
            double v = (Math.Sin(ph) + 0.18 * Math.Sin(2 * ph)) * env * gain;
            Add(i, v, v, 0.05);
        }
    }

    /// <summary>Plucked string (Karplus-Strong).</summary>
    static void Pluck(double start, int note, double gain, double pan, double decay)
    {
        int s0 = (int)(start * SR);
        double f = Midi(note);
        int period = Math.Max(2, (int)Math.Round(SR / f));
        var buf = new double[period];
        for (int k = 0; k < period; k++) buf[k] = Rng.NextDouble() * 2 - 1;
        int len = (int)(SR * 1.6);
        int idx = 0;
        double prev = 0, lp = 0;
        for (int k = 0; k < len; k++)
        {
            int i = s0 + k; if (i >= N) break;
            double cur = buf[idx];
            double next = decay * 0.5 * (cur + prev);
            prev = cur;
            buf[idx] = next;
            idx = (idx + 1) % period;
            lp += 0.35 * (cur - lp);
            double env = Smooth(k / (double)SR, 0, 0.003);
            double v = lp * gain * env;
            Add(i, v * (1 - pan), v * (1 + pan), 0.45);
        }
    }

    /// <summary>FM bell / glass chime.</summary>
    static void Bell(double start, int note, double gain, double pan, double length)
    {
        int s0 = (int)(start * SR), count = (int)(length * SR);
        double f = Midi(note);
        for (int k = 0; k < count; k++)
        {
            int i = s0 + k; if (i >= N) break;
            double t = k / (double)SR;
            double env = Math.Exp(-t * 2.2) * Smooth(t, 0, 0.004);
            double index = 2.2 * Math.Exp(-t * 5);
            double v = Math.Sin(2 * Math.PI * f * t + index * Math.Sin(2 * Math.PI * f * 3.5 * t)) * env * gain;
            v += 0.3 * Math.Sin(2 * Math.PI * f * 2 * t) * Math.Exp(-t * 4) * gain;
            Add(i, v * (1 - pan), v * (1 + pan), 0.7);
        }
    }

    static void Kick(double start, double gain)
    {
        int s0 = (int)(start * SR), count = (int)(0.45 * SR);
        double ph = 0;
        for (int k = 0; k < count; k++)
        {
            int i = s0 + k; if (i >= N) break;
            double t = k / (double)SR;
            double f = 48 + 90 * Math.Exp(-t * 32);
            ph += 2 * Math.PI * f / SR;
            double v = Math.Sin(ph) * Math.Exp(-t * 7) * gain;
            if (t < 0.004) v += (Rng.NextDouble() * 2 - 1) * 0.15 * gain;
            Add(i, v, v, 0.02);
        }
    }

    static void Snap(double start, double gain)
    {
        int s0 = (int)(start * SR), count = (int)(0.22 * SR);
        double bp = 0, lp = 0;
        for (int k = 0; k < count; k++)
        {
            int i = s0 + k; if (i >= N) break;
            double t = k / (double)SR;
            double n = Rng.NextDouble() * 2 - 1;
            lp += 0.45 * (n - lp); bp = n - lp;
            double v = (bp * Math.Exp(-t * 22) + 0.4 * Math.Sin(2 * Math.PI * 190 * t) * Math.Exp(-t * 30)) * gain;
            Add(i, v * 0.9, v, 0.35);
        }
    }

    static void Hat(double start, double gain, double pan)
    {
        int s0 = (int)(start * SR), count = (int)(0.07 * SR);
        double lp = 0;
        for (int k = 0; k < count; k++)
        {
            int i = s0 + k; if (i >= N) break;
            double t = k / (double)SR;
            double n = Rng.NextDouble() * 2 - 1;
            lp += 0.6 * (n - lp);
            double v = (n - lp) * Math.Exp(-t * 60) * gain;
            Add(i, v * (1 - pan), v * (1 + pan), 0.1);
        }
    }

    /// <summary>Band-passed noise that swells and sweeps (whoosh / riser).</summary>
    static void Sweep(double start, double len, double f0, double f1, double gain, bool riser)
    {
        int s0 = (int)(start * SR), count = (int)(len * SR);
        double low = 0, band = 0, ph = 0;
        for (int k = 0; k < count; k++)
        {
            int i = s0 + k; if (i >= N) break;
            double p = k / (double)count;
            double f = f0 * Math.Pow(f1 / f0, p);
            double fc = 2 * Math.Sin(Math.PI * Math.Min(f, SR / 6.0) / SR);
            double n = Rng.NextDouble() * 2 - 1;
            low += fc * band; double high = n - low - 0.5 * band; band += fc * high;
            double env = riser ? Math.Pow(p, 2.2) : Math.Sin(Math.PI * p);
            double v = band * env * gain;
            if (riser) { ph += 2 * Math.PI * (200 + 700 * p * p) / SR; v += Math.Sin(ph) * env * gain * 0.12; }
            double pan = riser ? 0 : (p - 0.5) * 0.8;
            Add(i, v * (1 - pan), v * (1 + pan), 0.5);
        }
    }

    static void Impact(double start, double gain)
    {
        int s0 = (int)(start * SR), count = (int)(2.2 * SR);
        double lp = 0;
        for (int k = 0; k < count; k++)
        {
            int i = s0 + k; if (i >= N) break;
            double t = k / (double)SR;
            double n = Rng.NextDouble() * 2 - 1;
            lp += 0.08 * (n - lp);
            double v = (Math.Sin(2 * Math.PI * (42 + 30 * Math.Exp(-t * 8)) * t) * Math.Exp(-t * 2.2) + lp * 1.6 * Math.Exp(-t * 5)) * gain;
            Add(i, v, v, 0.6);
        }
    }

    static void Pop(double start, double gain, double pan, double pitch)
    {
        int s0 = (int)(start * SR), count = (int)(0.18 * SR);
        double ph = 0;
        for (int k = 0; k < count; k++)
        {
            int i = s0 + k; if (i >= N) break;
            double t = k / (double)SR;
            ph += 2 * Math.PI * (pitch + pitch * 0.8 * (1 - Math.Exp(-t * 40))) / SR;
            double v = Math.Sin(ph) * Math.Exp(-t * 28) * Smooth(t, 0, 0.002) * gain;
            Add(i, v * (1 - pan), v * (1 + pan), 0.4);
        }
    }

    static void Click(double start, double gain)
    {
        int s0 = (int)(start * SR), count = (int)(0.05 * SR);
        for (int k = 0; k < count; k++)
        {
            double t = k / (double)SR;
            double v = (Math.Sin(2 * Math.PI * 2400 * t) * 0.6 + (Rng.NextDouble() * 2 - 1) * 0.4) * Math.Exp(-t * 120) * gain;
            Add(s0 + k, v, v, 0.25);
        }
        Pop(start + 0.035, gain * 0.7, 0, 520);
    }

    // ---------------------------------------------------------------- arrangement

    static readonly int[][] Chords = {
        new[] { 50, 54, 57, 61 },  // Dmaj7
        new[] { 47, 50, 54, 57 },  // Bm7
        new[] { 43, 47, 50, 54 },  // Gmaj7
        new[] { 45, 50, 52, 57 },  // Asus
    };
    static readonly int[] Roots = { 38, 35, 31, 33 };

    static void Arrange()
    {
        int bars = (int)Math.Ceiling(Duration / Bar);

        // Opening (0 - 6.4): a dark, slowly opening pad and a soft heartbeat.
        Pad(0.0, 6.0, new[] { 47, 50, 54, 59 }, 0.05, t => 260 + 500 * Smooth(t, 0, 6.2), 1);
        for (double t = 0.6; t < 5.6; t += Beat * 2) { Kick(t, 0.32); Kick(t + 0.22, 0.18); }
        Sweep(4.2, 2.2, 300, 9000, 0.55, true);
        Impact(6.4, 0.75);
        Bell(6.4, 86, 0.16, 0, 3.5);
        Bell(6.45, 81, 0.12, 0.3, 3.5);

        // Chord bed from the logo onwards.
        for (int b = 2; b < bars; b++)
        {
            double t = b * Bar;
            if (t < 6.4 - 0.01) continue;
            int c = b % 4;
            double start = Math.Max(t, 6.4);
            double len = Bar;
            if (t >= 55.6) break;
            Pad(start, len, Chords[c], 0.05, tt => 1200 + 1400 * Smooth(tt, 6.4, 12) + 400 * Smooth(tt, 41.6, 44), (b % 2 == 0) ? 1 : -1);
            if (t >= 12.0 - 0.01) Bass(start, len * 0.95, Roots[c], 0.15);
        }

        // Sparse bell arpeggio over the logo (6.4 - 12).
        int[] introBells = { 74, 78, 81, 85, 81, 78 };
        for (int k = 0; k < 9; k++) Bell(7.2 + k * Beat, introBells[k % introBells.Length], 0.07, (k % 2 == 0) ? -0.4 : 0.4, 2.5);

        // Groove (12 - 55.6).
        for (double t = 12.0; t < 55.6 - 0.01; t += Beat)
        {
            int beatInBar = (int)Math.Round((t % Bar) / Beat) % 4;
            Kick(t, 0.4);
            if (beatInBar == 1 || beatInBar == 3) Snap(t, 0.17);
            Hat(t + Beat / 2, 0.1, 0.3);
            if (t >= 41.6) Hat(t + Beat / 4, 0.05, -0.3);
        }
        // Plucked arpeggio in eighths.
        for (double t = 12.0; t < 55.6 - 0.01; t += Beat / 2)
        {
            int b = (int)(t / Bar) % 4, step = (int)Math.Round(t / (Beat / 2)) % 8;
            int[] ch = Chords[b];
            int[] pattern = { 0, 2, 1, 3, 2, 1, 3, 2 };
            int note = ch[pattern[step]] + 12;
            Pluck(t, note, 0.16, (step % 2 == 0) ? -0.35 : 0.35, 0.996);
            if (t >= 41.6 && step % 4 == 2) Pluck(t + Beat / 4, ch[3] + 24, 0.07, 0.5, 0.995);
        }

        // Moments in the video.
        Sweep(15.6, 1.2, 4000, 500, 0.35, false);     // blur falls like a curtain
        Sweep(18.1, 1.0, 500, 4000, 0.3, false);      // ...and lifts
        Sweep(23.8, 1.0, 800, 6000, 0.3, false);      // wallpaper sweep
        Sweep(27.6, 0.8, 6000, 800, 0.22, false);
        Pop(30.2, 0.25, 0, 420);                       // the cover shortcut
        Bell(32.35, 90, 0.12, 0, 2.0);                 // the cover appears
        Bell(32.38, 85, 0.08, 0.2, 2.0);
        Click(37.55, 0.35);                            // the lock
        Pop(38.1, 0.12, -0.3, 260); Pop(38.35, 0.1, 0.3, 240);  // a tug that goes nowhere
        Pop(39.3, 0.22, 0, 420);                       // Ctrl + Alt + B
        Sweep(40.0, 0.9, 3000, 9000, 0.25, false);    // the cover dissolves
        Sweep(41.3, 0.7, 600, 5000, 0.22, false);     // into the features
        Pop(42.35, 0.25, -0.4, 500); Pop(43.75, 0.25, 0, 560); Pop(46.75, 0.25, 0.4, 620);
        Sweep(49.5, 0.7, 600, 5000, 0.2, false);
        Bell(50.9, 93, 0.09, 0, 2.5);
        Pop(52.45, 0.22, -0.3, 600); Pop(53.6, 0.22, 0, 660); Pop(54.3, 0.22, 0.3, 720);
        Sweep(55.1, 0.9, 500, 7000, 0.28, false);

        // Outro (55.6 - 64): drums out, a warm open chord and a little melody on the tagline.
        Impact(55.6, 0.35);
        Pad(55.6, 6.4, new[] { 50, 57, 61, 64, 66 }, 0.055, t => 2600 - 1400 * Smooth(t, 60, 64), 1);
        Bass(55.6, 6.0, 38, 0.2);
        Bell(56.1, 81, 0.1, 0, 3.0);
        Bell(57.3, 78, 0.12, -0.3, 3.0);
        Bell(58.5, 81, 0.12, 0.3, 3.0);
        Bell(59.72, 85, 0.14, 0, 4.0);
        Bell(59.74, 90, 0.07, 0, 4.0);
    }

    // ---------------------------------------------------------------- reverb and output

    static void Reverb()
    {
        int[] combs = { 1557, 1617, 1491, 1422, 1277, 1356, 1188, 1116 };
        int[] allpasses = { 556, 441, 341, 225 };
        float[] outL = Freeverb(RvL, combs, allpasses, 0);
        float[] outR = Freeverb(RvR, combs, allpasses, 23);
        for (int i = 0; i < N; i++) { L[i] += outL[i] * 0.32f; R[i] += outR[i] * 0.32f; }
    }

    static float[] Freeverb(float[] input, int[] combs, int[] allpasses, int spread)
    {
        var output = new float[N];
        double scale = SR / 44100.0;
        foreach (int baseLen in combs)
        {
            int len = (int)((baseLen + spread) * scale);
            var buf = new float[len];
            int idx = 0; double store = 0;
            for (int i = 0; i < N; i++)
            {
                double y = buf[idx];
                store = y * 0.75 + store * 0.25;
                buf[idx] = (float)(input[i] * 0.015 + store * 0.86);
                idx = (idx + 1) % len;
                output[i] += (float)y;
            }
        }
        foreach (int baseLen in allpasses)
        {
            int len = (int)((baseLen + spread) * scale);
            var buf = new float[len];
            int idx = 0;
            for (int i = 0; i < N; i++)
            {
                double b = buf[idx];
                double y = -output[i] + b;
                buf[idx] = (float)(output[i] + b * 0.5);
                idx = (idx + 1) % len;
                output[i] = (float)y;
            }
        }
        return output;
    }

    static void Main(string[] args)
    {
        string path = args.Length > 0 ? args[0] : "music.wav";
        Arrange();
        Reverb();
        // Gentle master: high-pass the rumble, soft-clip, fade in/out, normalize.
        double hpL = 0, hpR = 0, peak = 0;
        double a = Math.Exp(-2 * Math.PI * 28 / SR);
        double pl = 0, pr = 0;
        for (int i = 0; i < N; i++)
        {
            double t = i / (double)SR;
            double l = L[i], r = R[i];
            hpL = a * (hpL + l - pl); pl = l;
            hpR = a * (hpR + r - pr); pr = r;
            double fade = Smooth(t, 0, 0.4) * (1 - Smooth(t, Duration - 2.2, Duration));
            L[i] = (float)(Math.Tanh(hpL * 1.1) * fade);
            R[i] = (float)(Math.Tanh(hpR * 1.1) * fade);
            peak = Math.Max(peak, Math.Max(Math.Abs(L[i]), Math.Abs(R[i])));
        }
        double gain = 0.89 / Math.Max(peak, 1e-6);
        using (var w = new BinaryWriter(File.Create(path)))
        {
            int bytes = N * 4;
            w.Write("RIFF".ToCharArray()); w.Write(36 + bytes); w.Write("WAVE".ToCharArray());
            w.Write("fmt ".ToCharArray()); w.Write(16); w.Write((short)1); w.Write((short)2); w.Write(SR); w.Write(SR * 4); w.Write((short)4); w.Write((short)16);
            w.Write("data".ToCharArray()); w.Write(bytes);
            for (int i = 0; i < N; i++)
            {
                w.Write((short)Clamp(L[i] * gain * 32767, -32768, 32767));
                w.Write((short)Clamp(R[i] * gain * 32767, -32768, 32767));
            }
        }
        Console.WriteLine("wrote {0} ({1:0.0}s, peak gain {2:0.00})", path, Duration, gain);
    }
}
