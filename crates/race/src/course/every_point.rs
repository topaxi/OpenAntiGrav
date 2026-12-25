//! [`Course::locate`]'s search with nothing left out: every point of the ring's window and
//! every sample of every route is measured. What the search in use is held against.

use super::{Course, Fix, Located, Route};
use oag_core::math::Vec3;

/// `course.locate(position, hint)` by looking at every point.
pub fn locate(course: &Course, position: Vec3, hint: usize) -> Located {
    located(course, fix(course, position, hint))
}

fn fix(course: &Course, position: Vec3, hint: usize) -> Fix {
    let count = course.positions.len();
    let span = Course::WINDOW.min(count / 2);
    let window = (0..=span * 2).map(|i| (hint + count - span + i) % count);
    let near = nearer(
        on_ring(course, position, window),
        on_routes(course, position, Some(hint)),
    );
    if near.offset() <= course.max_half_width * Course::REACQUIRE_HALF_WIDTHS {
        return near;
    }
    nearer(
        on_ring(course, position, 0..count),
        on_routes(course, position, None),
    )
}

fn nearer(on_ring: Fix, on_route: Option<Fix>) -> Fix {
    on_route
        .filter(|fix| fix.offset() < on_ring.offset())
        .unwrap_or(on_ring)
}

fn on_ring(course: &Course, position: Vec3, points: impl Iterator<Item = usize>) -> Fix {
    let points = points.map(|index| (index, course.positions[index]));
    let (index, offset) = nearest(position, points).expect("a ring has points");
    Fix::Ring { index, offset }
}

fn on_routes(course: &Course, position: Vec3, around: Option<usize>) -> Option<Fix> {
    let spacing = course.length / course.positions.len() as f32;
    let reach = Course::ROUTE_WINDOW as f32 * spacing;
    let samples = course.routes.iter().enumerate().flat_map(|(r, route)| {
        let past = around.map(|around| course.distance[around] - course.distance[route.split]);
        let near = move |i: usize| {
            past.is_none_or(|past| {
                let place = route.fraction(i) * ring_span(course, route) - past;
                let apart = place.rem_euclid(course.length);
                apart.min(course.length - apart) <= reach
            })
        };
        let samples = (0..route.len()).filter(move |&i| near(i));
        samples.map(move |i| ((r, i), route.positions[i]))
    });
    let ((route, sample), offset) = nearest(position, samples)?;
    Some(Fix::Route {
        route,
        sample,
        offset,
    })
}

fn nearest<T>(position: Vec3, points: impl Iterator<Item = (T, Vec3)>) -> Option<(T, f32)> {
    let mut best: Option<(T, f32)> = None;
    for (key, point) in points {
        let distance = (point - position).length();
        if best
            .as_ref()
            .is_none_or(|(_, previous)| distance < *previous)
        {
            best = Some((key, distance));
        }
    }
    best
}

fn ring_span(course: &Course, route: &Route) -> f32 {
    (course.distance[route.merge] - course.distance[route.split]).rem_euclid(course.length)
}

fn located(course: &Course, fix: Fix) -> Located {
    let start = course.distance[course.start_index];
    match fix {
        Fix::Ring { index, offset } => Located {
            index,
            progress: (course.distance[index] - start).rem_euclid(course.length),
            offset,
        },
        Fix::Route {
            route,
            sample,
            offset,
        } => {
            let route = &course.routes[route];
            let along = route.fraction(sample) * ring_span(course, route);
            let from = course.distance[route.split];
            Located {
                index: course.advance(route.split, along),
                progress: (from + along - start).rem_euclid(course.length),
                offset,
            }
        }
    }
}
