/* The only code that touches FFmpeg's structs. Rust holds an opaque pointer. */
#include <stddef.h>
#include <stdint.h>
#include <string.h>

#include <libavcodec/avcodec.h>
#include <libavutil/channel_layout.h>
#include <libavutil/cpu.h>
#include <libavutil/error.h>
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

struct oag_av *oag_av_open(const char *name, int channels, int sample_rate,
                           int block_align, int *err)
{
    const AVCodec *codec = avcodec_find_decoder_by_name(name);
    struct oag_av *d;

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
    av_channel_layout_default(&d->ctx->ch_layout, channels);
    d->ctx->sample_rate = sample_rate;
    d->ctx->block_align = block_align;
    *err = avcodec_open2(d->ctx, codec, NULL);
    if (*err < 0) {
        oag_av_close(d);
        return NULL;
    }
    return d;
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
