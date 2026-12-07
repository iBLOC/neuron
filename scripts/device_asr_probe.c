/* 探针 —— **真机手机录音 → 端脑 → neuron**（2026-12-08）。
 *
 * 它在**真机上**做三件事，逐字复刻手机 App 那条链路：
 *   1. AAudio 采手机麦克风（16000 Hz / 单声道 / PCM16）
 *      —— 与 PcmAudioRecorder.kt（SAMPLE_RATE=16000 / CHANNEL_IN_MONO /
 *         ENCODING_PCM_16BIT）**同口径**；
 *      同时用 AAudio(OUTPUT) 把一段已知 WAV 放到扬声器 ⇒ 麦克风采到「已知内容」。
 *   2. 写成 44 字节 RIFF 头的 WAV
 *      —— 与 asr_engine.dart 的 pcmToWav() **逐字段同序**。
 *   3. base64 后 POST /api/telencephalon/voice/transcribe
 *      —— 与 asr_engine.dart 的 transcribe() **同路由、同请求体形状**。
 *
 * 它**必须以 App 的身份跑**（run-as com.ibloc.shadow）：
 *   shell 身份打不开 /dev/snd（ALSA 那条路：Permission denied），
 *   而 App 有 RECORD_AUDIO（granted=true）⇒ ⇒ run-as 之后继承得到。
 *
 * 用法：
 *   run-as com.ibloc.shadow sh -c 'cd files && ./device_asr_probe --port 39753  *     --play-src files/en_play.wav --out files/mic.wav --seconds 12'
 */

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>
#include <unistd.h>
#include <pthread.h>
#include <sys/socket.h>
#include <netinet/in.h>
#include <arpa/inet.h>
#include <aaudio/AAudio.h>

/* 真机手机录音探针（probe4）—— 复刻手机 App 那条链路：
 *   AAudio(INPUT, 16 kHz, mono, PCM16)  == PcmAudioRecorder.kt (16000/MONO/PCM_16BIT)
 *   44 字节 RIFF 头                    == asr_engine.dart 的 pcmToWav
 *   base64 -> POST /api/telencephalon/voice/transcribe == asr_engine.dart 的 transcribe()
 * 回放：AAudio(OUTPUT) 循环放一段已知 WAV，让麦克风采到「已知内容」。
 */

static AAudioStream *g_play = NULL;
static short *g_play_pcm = NULL;
static size_t g_play_frames = 0;
static volatile int g_play_done = 0;

static void *play_thread(void *arg) {
  (void)arg;
  size_t off = 0;
  int stalls = 0;
  while (!g_play_done) {
    if (off >= g_play_frames) off = 0;
    size_t remain = g_play_frames - off;
    int want = remain > 1024 ? 1024 : (int)remain;
    ssize_t w = AAudioStream_write(g_play, g_play_pcm + off, want, 1000000000LL);
    if (w < 0) { printf("play: write err=%d (%s)\n", (int)w, AAudio_convertResultToText((aaudio_result_t)w)); break; }
    if (w == 0) { if (++stalls > 20) { printf("play: stalled\n"); break; } usleep(50000); continue; }
    stalls = 0;
    off += (size_t)w;
  }
  printf("play: thread end after %zu frames\n", off);
  return NULL;
}

static int write_u32(FILE *f, unsigned int v) {
  unsigned char b[4] = { (unsigned char)(v & 0xff), (unsigned char)((v >> 8) & 0xff),
                          (unsigned char)((v >> 16) & 0xff), (unsigned char)((v >> 24) & 0xff) };
  return fwrite(b, 1, 4, f) == 4;
}
static int write_u16(FILE *f, unsigned int v) {
  unsigned char b[2] = { (unsigned char)(v & 0xff), (unsigned char)((v >> 8) & 0xff) };
  return fwrite(b, 1, 2, f) == 2;
}
static int write_wav(const char *path, const short *pcm, size_t frames, unsigned rate, unsigned ch) {
  FILE *f = fopen(path, "wb");
  if (!f) { printf("ERR open %s\n", path); return -1; }
  unsigned int bits = 16, byte_rate = rate * ch * bits / 8, block_align = ch * bits / 8;
  unsigned int data_len = (unsigned int)(frames * ch * (bits / 8));
  int ok = 1;
  ok &= fwrite("RIFF", 1, 4, f) == 4;  ok &= write_u32(f, 36 + data_len);
  ok &= fwrite("WAVE", 1, 4, f) == 4;  ok &= fwrite("fmt ", 1, 4, f) == 4;
  ok &= write_u32(f, 16);              ok &= write_u16(f, 1);
  ok &= write_u16(f, ch);              ok &= write_u32(f, rate);
  ok &= write_u32(f, byte_rate);       ok &= write_u16(f, block_align);
  ok &= write_u16(f, bits);            ok &= fwrite("data", 1, 4, f) == 4;
  ok &= write_u32(f, data_len);
  if (ok) ok = fwrite(pcm, 1, data_len, f) == data_len;
  fclose(f);
  return ok ? 0 : -1;
}

static const char B64[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
static char *b64_encode(const unsigned char *in, size_t n) {
  size_t out_len = ((n + 2) / 3) * 4;
  char *out = (char *)malloc(out_len + 1);
  size_t i = 0, o = 0;
  while (i + 3 <= n) {
    unsigned v = (in[i] << 16) | (in[i+1] << 8) | in[i+2];
    out[o++] = B64[(v >> 18) & 63]; out[o++] = B64[(v >> 12) & 63];
    out[o++] = B64[(v >> 6) & 63];  out[o++] = B64[v & 63];
    i += 3;
  }
  if (n - i == 1) { unsigned v = in[i] << 16;
    out[o++] = B64[(v >> 18) & 63]; out[o++] = B64[(v >> 12) & 63]; out[o++] = '='; out[o++] = '=';
  } else if (n - i == 2) { unsigned v = (in[i] << 16) | (in[i+1] << 8);
    out[o++] = B64[(v >> 18) & 63]; out[o++] = B64[(v >> 12) & 63]; out[o++] = B64[(v >> 6) & 63]; out[o++] = '='; }
  out[o] = 0;
  return out;
}

static int http_post_json(int port, const char *path, const char *token, const char *json, char **resp_out) {
  int fd = socket(AF_INET, SOCK_STREAM, 0);
  if (fd < 0) return -1;
  struct sockaddr_in addr; memset(&addr, 0, sizeof(addr));
  addr.sin_family = AF_INET; addr.sin_port = htons((unsigned short)port);
  addr.sin_addr.s_addr = inet_addr("127.0.0.1");
  if (connect(fd, (struct sockaddr *)&addr, sizeof(addr)) != 0) { close(fd); return -1; }
  size_t jlen = strlen(json);
  char head[1024];
  int hn = snprintf(head, sizeof(head),
    "POST %s HTTP/1.1\r\nHost: 127.0.0.1:%d\r\nx-admin-token: %s\r\n"
    "Content-Type: application/json\r\nContent-Length: %zu\r\nConnection: close\r\n\r\n",
    path, port, token, jlen);
  if (write(fd, head, (size_t)hn) != hn) { close(fd); return -1; }
  size_t off = 0;
  while (off < jlen) {
    ssize_t w = write(fd, json + off, jlen - off);
    if (w <= 0) { close(fd); return -1; }
    off += (size_t)w;
  }
  static char buf[1 << 20];
  size_t got = 0;
  while (got < sizeof(buf) - 1) {
    ssize_t r = read(fd, buf + got, sizeof(buf) - 1 - got);
    if (r <= 0) break;
    got += (size_t)r;
  }
  buf[got] = 0; close(fd);
  if (resp_out) *resp_out = strdup(buf);
  return 0;
}

static char *read_all(const char *path, size_t *out_n) {
  FILE *f = fopen(path, "rb");
  if (!f) return NULL;
  fseek(f, 0, SEEK_END); long n = ftell(f); fseek(f, 0, SEEK_SET);
  char *b = (char *)malloc((size_t)n + 1);
  size_t got = fread(b, 1, (size_t)n, f);
  fclose(f); b[got] = 0; if (out_n) *out_n = got;
  return b;
}

int main(int argc, char **argv) {
  const char *out_wav = "files/mic.wav", *token_file = "files/admin.key";
  const char *post_path = "/api/telencephalon/voice/transcribe";
  const char *play_src = "files/en_play.wav";
  int port = 0; double seconds = 8.0; unsigned rate = 16000, ch = 1;
  int do_post = 1, do_play = 1;
  for (int i = 1; i < argc; i++) {
    if (!strcmp(argv[i], "--out") && i + 1 < argc) out_wav = argv[++i];
    else if (!strcmp(argv[i], "--token") && i + 1 < argc) token_file = argv[++i];
    else if (!strcmp(argv[i], "--path") && i + 1 < argc) post_path = argv[++i];
    else if (!strcmp(argv[i], "--port") && i + 1 < argc) port = atoi(argv[++i]);
    else if (!strcmp(argv[i], "--seconds") && i + 1 < argc) seconds = atof(argv[++i]);
    else if (!strcmp(argv[i], "--play-src") && i + 1 < argc) play_src = argv[++i];
    else if (!strcmp(argv[i], "--no-post")) do_post = 0;
    else if (!strcmp(argv[i], "--no-play")) do_play = 0;
  }
  if (!port) { printf("ERR need --port\n"); return 2; }

  pthread_t th;
  int have_thread = 0;
  if (do_play) {
    size_t pn = 0;
    char *praw = read_all(play_src, &pn);
    if (!praw || pn <= 44) printf("play: read failed\n");
    else {
      g_play_pcm = (short *)malloc(pn - 44);
      memcpy(g_play_pcm, praw + 44, pn - 44);
      g_play_frames = (pn - 44) / 2;
      AAudioStreamBuilder *pb = NULL;
      AAudio_createStreamBuilder(&pb);
      AAudioStreamBuilder_setDirection(pb, AAUDIO_DIRECTION_OUTPUT);
      AAudioStreamBuilder_setFormat(pb, AAUDIO_FORMAT_PCM_I16);
      AAudioStreamBuilder_setChannelCount(pb, 1);
      AAudioStreamBuilder_setSampleRate(pb, (int)rate);
      AAudioStreamBuilder_setUsage(pb, AAUDIO_USAGE_MEDIA);
      aaudio_result_t pr = AAudioStreamBuilder_openStream(pb, &g_play);
      printf("play: frames=%zu open=%d (%s)\n", g_play_frames, (int)pr, AAudio_convertResultToText(pr));
      if (pr == AAUDIO_OK) {
        AAudioStream_requestStart(g_play);
        aaudio_stream_state_t pn2 = AAUDIO_STREAM_STATE_STARTED;
        AAudioStream_waitForStateChange(g_play, AAUDIO_STREAM_STATE_STARTED, &pn2, 2000000000LL);
        printf("play: state=%d sr=%d\n", (int)AAudioStream_getState(g_play), AAudioStream_getSampleRate(g_play));
        have_thread = pthread_create(&th, NULL, play_thread, NULL) == 0;
        if (!have_thread) printf("ERR thread\n");
      } else g_play = NULL;
    }
  }

  AAudioStreamBuilder *b = NULL;
  if (AAudio_createStreamBuilder(&b) != AAUDIO_OK) { printf("ERR builder\n"); return 3; }
  AAudioStreamBuilder_setDirection(b, AAUDIO_DIRECTION_INPUT);
  AAudioStreamBuilder_setFormat(b, AAUDIO_FORMAT_PCM_I16);
  AAudioStreamBuilder_setChannelCount(b, (int)ch);
  AAudioStreamBuilder_setSampleRate(b, (int)rate);
  AAudioStreamBuilder_setUsage(b, AAUDIO_USAGE_MEDIA);
  AAudioStream *st = NULL;
  aaudio_result_t r = AAudioStreamBuilder_openStream(b, &st);
  if (r != AAUDIO_OK) { printf("ERR open input %d (%s)\n", (int)r, AAudio_convertResultToText(r)); return 4; }
  printf("input: sr=%d ch=%d fmt=%d state=%d\n", AAudioStream_getSampleRate(st),
         AAudioStream_getChannelCount(st), (int)AAudioStream_getFormat(st), (int)AAudioStream_getState(st));
  AAudioStream_requestStart(st);
  aaudio_stream_state_t nxt = AAUDIO_STREAM_STATE_STARTED;
  AAudioStream_waitForStateChange(st, AAUDIO_STREAM_STATE_STARTED, &nxt, 3000000000LL);

  size_t target = (size_t)(seconds * rate);
  short *pcm = (short *)malloc(target * sizeof(short));
  size_t frames = 0; int16_t peak = 0; double sum2 = 0;
  while (frames < target) {
    int want = (int)(target - frames); if (want > 4096) want = 4096;
    ssize_t got = AAudioStream_read(st, pcm + frames, want, 0);
    if (got < 0) { printf("ERR read %d\n", (int)got); break; }
    if (got == 0) continue;
    for (ssize_t i = 0; i < got; i++) {
      int16_t v = pcm[frames + i]; if (v < 0) v = -v;
      if (v > peak) peak = v;
      sum2 += (double)v * (double)v;
    }
    frames += (size_t)got;
  }
  g_play_done = 1;
  if (have_thread) pthread_join(th, NULL);
  AAudioStream_requestStop(st); AAudioStream_close(st); AAudioStreamBuilder_delete(b);
  if (g_play) { AAudioStream_requestStop(g_play); AAudioStream_close(g_play); }

  double rms = frames ? sqrt(sum2 / (double)frames) : 0.0;
  printf("capture: frames=%zu rate=%u dur=%.3f peak=%d rms=%.1f\n", frames, rate, (double)frames / rate, peak, rms);
  if (write_wav(out_wav, pcm, frames, rate, ch) != 0) { printf("ERR write wav\n"); return 5; }
  printf("wav: %s bytes=%zu\n", out_wav, 44 + frames * 2);
  if (!do_post) return 0;

  size_t wn = 0;
  char *raw = read_all(out_wav, &wn);
  if (!raw) { printf("ERR reread wav\n"); return 6; }
  char *b64 = b64_encode((unsigned char *)raw, wn);
  size_t jlen = strlen(b64) + 32;
  char *json = (char *)malloc(jlen);
  snprintf(json, jlen, "{\"audio\":\"%s\"}", b64);
  size_t tok_n = 0;
  char *tok = read_all(token_file, &tok_n);
  if (!tok) { printf("ERR token file %s\n", token_file); return 7; }
  while (tok_n && (tok[tok_n-1] == '\n' || tok[tok_n-1] == '\r' || tok[tok_n-1] == ' ')) tok[--tok_n] = 0;
  char *resp = NULL;
  if (http_post_json(port, post_path, tok, json, &resp) != 0) { printf("ERR post\n"); return 8; }
  printf("HTTP_RESPONSE_BEGIN\n%s\nHTTP_RESPONSE_END\n", resp);
  return 0;
}
