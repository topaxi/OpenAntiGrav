/* The only code that touches FFmpeg's structs. Rust holds an opaque pointer. */
#include <stddef.h>
#include <stdint.h>
#include <string.h>

#include <libavcodec/avcodec.h>
#include <libavutil/channel_layout.h>
#include <libavutil/cpu.h>
#include <libavutil/error.h>
#include <libavutil/log.h>
#include <libavutil/mem.h>

struct oag_av {
    AVCodecContext *ctx;
    AVPacket *pkt;
    AVFrame *frame;
    int channels;
};

void oag_av_force_c_paths(void)
{
    av_force_cpu_flags(0);
}

void oag_av_strerror(int err, char *buf, size_t len)
{
    av_strerror(err, buf, len);
}

void oag_av_close(struct oag_av *d)
{
    if (!d)
        return;
    avcodec_free_context(&d->ctx);
    av_packet_free(&d->pkt);
    av_frame_free(&d->frame);
    av_free(d);
}

/* `channels` is 0 for a video decoder. */
struct oag_av *oag_av_open(const char *name, int channels, int sample_rate,
                           int block_align, const uint8_t *extradata,
                           int extradata_size, int *err)
{
    const AVCodec *codec;
    struct oag_av *d;

    /* Every failure comes back as a return code, which Rust reports; the
       library's own lines would go to a stderr nobody reads. */
    av_log_set_level(AV_LOG_QUIET);
    codec = avcodec_find_decoder_by_name(name);
    if (!codec) {
        *err = AVERROR_DECODER_NOT_FOUND;
        return NULL;
    }
    d = av_mallocz(sizeof(*d));
    if (!d) {
        *err = AVERROR(ENOMEM);
        return NULL;
    }
    d->channels = channels;
    d->ctx = avcodec_alloc_context3(codec);
    d->pkt = av_packet_alloc();
    d->frame = av_frame_alloc();
    if (!d->ctx || !d->pkt || !d->frame) {
        *err = AVERROR(ENOMEM);
        oag_av_close(d);
        return NULL;
    }
    if (channels > 0)
        av_channel_layout_default(&d->ctx->ch_layout, channels);
    d->ctx->sample_rate = sample_rate;
    d->ctx->block_align = block_align;
    if (extradata_size > 0) {
        d->ctx->extradata = av_mallocz(extradata_size + AV_INPUT_BUFFER_PADDING_SIZE);
        if (!d->ctx->extradata) {
            *err = AVERROR(ENOMEM);
            oag_av_close(d);
            return NULL;
        }
        memcpy(d->ctx->extradata, extradata, extradata_size);
        d->ctx->extradata_size = extradata_size;
    }
    *err = avcodec_open2(d->ctx, codec, NULL);
    if (*err < 0) {
        oag_av_close(d);
        return NULL;
    }
    return d;
}

/*
 * A picture decoder. `codec_tag` and `extradata` are what a container's
 * demuxer would hand it (Bink reads its revision and flags from them), and
 * `threads` above 1 turns on frame threading, which delays the output by that
 * many packets but changes no pixel.
 */
struct oag_av *oag_av_open_video(const char *name, int width, int height,
                                 uint32_t codec_tag, const uint8_t *extradata,
                                 int extradata_size, int threads, int *err)
{
    const AVCodec *codec;
    struct oag_av *d;

    av_log_set_level(AV_LOG_QUIET);
    codec = avcodec_find_decoder_by_name(name);
    if (!codec) {
        *err = AVERROR_DECODER_NOT_FOUND;
        return NULL;
    }
    d = av_mallocz(sizeof(*d));
    if (!d) {
        *err = AVERROR(ENOMEM);
        return NULL;
    }
    d->ctx = avcodec_alloc_context3(codec);
    d->pkt = av_packet_alloc();
    d->frame = av_frame_alloc();
    if (!d->ctx || !d->pkt || !d->frame) {
        *err = AVERROR(ENOMEM);
        oag_av_close(d);
        return NULL;
    }
    d->ctx->width = width;
    d->ctx->height = height;
    d->ctx->codec_tag = codec_tag;
    d->ctx->thread_count = threads > 0 ? threads : 1;
    d->ctx->thread_type = FF_THREAD_FRAME;
    if (extradata_size > 0) {
        d->ctx->extradata = av_mallocz(extradata_size + AV_INPUT_BUFFER_PADDING_SIZE);
        if (!d->ctx->extradata) {
            *err = AVERROR(ENOMEM);
            oag_av_close(d);
            return NULL;
        }
        memcpy(d->ctx->extradata, extradata, extradata_size);
        d->ctx->extradata_size = extradata_size;
    }
    *err = avcodec_open2(d->ctx, codec, NULL);
    if (*err < 0) {
        oag_av_close(d);
        return NULL;
    }
    return d;
}

/* Drops every buffered packet and picture, for a seek back to the start. */
void oag_av_flush(struct oag_av *d)
{
    avcodec_flush_buffers(d->ctx);
}

/*
 * Sends one picture packet; `key` marks it as a keyframe, which Bink's decoder
 * reads off the packet. A zero length is the drain request. AVERROR(EAGAIN)
 * means a picture must be received first.
 */
int oag_av_send_video(struct oag_av *d, const uint8_t *data, int len, int key)
{
    int ret;

    if (len == 0)
        return avcodec_send_packet(d->ctx, NULL);
    ret = av_new_packet(d->pkt, len);
    if (ret < 0)
        return ret;
    memcpy(d->pkt->data, data, len);
    if (key)
        d->pkt->flags |= AV_PKT_FLAG_KEY;
    ret = avcodec_send_packet(d->ctx, d->pkt);
    av_packet_unref(d->pkt);
    return ret;
}

/* A zero length flushes the decoder. */
int oag_av_send(struct oag_av *d, const uint8_t *data, int len)
{
    int ret;

    if (len == 0)
        return avcodec_send_packet(d->ctx, NULL);
    /* av_new_packet appends the padding libavcodec's bit readers require. */
    ret = av_new_packet(d->pkt, len);
    if (ret < 0)
        return ret;
    memcpy(d->pkt->data, data, len);
    ret = avcodec_send_packet(d->ctx, d->pkt);
    av_packet_unref(d->pkt);
    return ret;
}

/*
 * Writes one frame as interleaved floats. Returns its samples per channel, 0
 * when the decoder needs more input or is drained, or a negative AVERROR.
 */
int oag_av_receive_audio(struct oag_av *d, float *out, size_t cap)
{
    int ret = avcodec_receive_frame(d->ctx, d->frame);
    int channels, n, c, i;

    if (ret == AVERROR(EAGAIN) || ret == AVERROR_EOF)
        return 0;
    if (ret < 0)
        return ret;

    channels = d->frame->ch_layout.nb_channels;
    n = d->frame->nb_samples;
    if (channels != d->channels) {
        ret = AVERROR_INVALIDDATA;
    } else if ((size_t)n * (size_t)channels > cap) {
        ret = AVERROR(ENOSPC);
    } else if (d->frame->format == AV_SAMPLE_FMT_FLTP) {
        for (c = 0; c < channels; c++) {
            const float *plane = (const float *)d->frame->extended_data[c];
            for (i = 0; i < n; i++)
                out[i * channels + c] = plane[i];
        }
        ret = n;
    } else if (d->frame->format == AV_SAMPLE_FMT_FLT) {
        memcpy(out, d->frame->data[0], (size_t)n * channels * sizeof(float));
        ret = n;
    } else {
        ret = AVERROR_PATCHWELCOME;
    }
    av_frame_unref(d->frame);
    return ret;
}

/* What `oag_av_receive_video` returns once a drained decoder has no picture left. */
#define OAG_AV_DRAINED (-0x7fff)

/*
 * Writes one frame's 4:2:0 planes, tightly packed. Returns the bytes written, 0
 * when the decoder needs more input, OAG_AV_DRAINED once drained, or a negative
 * AVERROR (ENOSPC for a picture larger than `cap`).
 */
int oag_av_receive_video(struct oag_av *d, uint8_t *out, size_t cap, int *width,
                         int *height)
{
    int ret = avcodec_receive_frame(d->ctx, d->frame);
    size_t at = 0;
    int p, y;

    if (ret == AVERROR(EAGAIN))
        return 0;
    if (ret == AVERROR_EOF)
        return OAG_AV_DRAINED;
    if (ret < 0)
        return ret;

    *width = d->frame->width;
    *height = d->frame->height;
    /* Bink's alpha plane, the fourth, is not copied. */
    if (d->frame->format != AV_PIX_FMT_YUV420P &&
        d->frame->format != AV_PIX_FMT_YUVJ420P &&
        d->frame->format != AV_PIX_FMT_YUVA420P) {
        ret = AVERROR_PATCHWELCOME;
    } else {
        for (p = 0; p < 3 && ret >= 0; p++) {
            int w = p ? (d->frame->width + 1) / 2 : d->frame->width;
            int h = p ? (d->frame->height + 1) / 2 : d->frame->height;
            if (at + (size_t)w * h > cap) {
                ret = AVERROR(ENOSPC);
                break;
            }
            for (y = 0; y < h; y++, at += w)
                memcpy(out + at, d->frame->data[p] + y * d->frame->linesize[p], w);
        }
    }
    av_frame_unref(d->frame);
    return ret < 0 ? ret : (int)at;
}
