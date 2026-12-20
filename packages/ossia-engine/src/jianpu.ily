#(define ossia-jianpu-staves (make-hash-table))
#(define ossia-jianpu-beam-anchors (make-weak-key-hash-table))
#(define ossia-jianpu-mmr-numbers (make-weak-key-hash-table))
#(define ossia-jianpu-grace-scale 0.65)
#(define ossia-jianpu-major '(0 2 4 5 7 9 11))
#(define ossia-jianpu-labels '("C" "D" "E" "F" "G" "A" "B"))

#(define (ossia-jianpu-reject event feature)
   (let ((origin (and (ly:stream-event? event) (ly:event-property event 'origin #f))))
     (if (ly:input-location? origin)
         (ly:input-warning origin "Ossia Jianpu: ~a" feature)
         (ly:warning "Ossia Jianpu: ~a" feature))))

#(define (ossia-jianpu-accidental alteration)
   (case alteration
     ((-2) "accidentals.flatflat") ((-1) "accidentals.flat")
     ((1) "accidentals.sharp") ((2) "accidentals.doublesharp")
     (else #f)))

#(define (ossia-jianpu-key event)
   (let* ((tonic (ly:event-property event 'tonic #f))
          (entries (ly:event-property event 'pitch-alist '())))
     (and (ly:pitch? tonic)
          (every (lambda (entry)
                   (and (integer? (car entry)) (memv (cdr entry) '(-1/2 0 1/2))))
                 entries)
          (let* ((fifths (* 2 (apply + (map cdr entries))))
                 (major (modulo (* 4 fifths) 7))
                 (major-semitone (+ (list-ref ossia-jianpu-major major)
                                    (* 2 (or (assv-ref entries major) 0))))
                 (name (ly:pitch-notename tonic))
                 (degree (modulo (- name major) 7))
                 (alteration (* 2 (ly:pitch-alteration tonic))))
            (and (<= -7 fifths 7)
                 (memv degree '(0 5))
                 (= alteration (* 2 (or (assv-ref entries name) 0)))
                 (every
                   (lambda (step)
                     (= (+ (list-ref ossia-jianpu-major step)
                           (* 2 (or (assv-ref entries step) 0))
                           (if (< step major) 12 0))
                        (+ major-semitone (list-ref ossia-jianpu-major (modulo (- step major) 7)))))
                   (iota 7))
                 (list major major-semitone (if (= degree 0) "1 = " "6 = ")
                       (list-ref ossia-jianpu-labels name) alteration))))))

#(define ossia-jianpu-default-key '(0 0 "1 = " "C" 0))

#(define (ossia-jianpu-dots count)
   (make-concat-markup (make-list count (make-simple-markup "."))))

#(define (ossia-jianpu-digit grob number)
   (let* ((text (grob-interpret-markup grob
                  (make-fontsize-markup 0
                    (make-bold-markup (make-simple-markup number))))))
     (ly:stencil-aligned-to (ly:stencil-aligned-to text X CENTER) Y CENTER)))

#(define (ossia-jianpu-underline-base grob)
   (- (car (ly:stencil-extent (ossia-jianpu-digit grob "0") Y)) 0.24))

#(define (ossia-jianpu-underline left right y level scale)
   (let ((at (- y (* 0.27 level scale))))
     (make-line-stencil (* 0.11 scale) left at right at)))

#(define (ossia-jianpu-rhythm-beam? beam)
   (and (ly:grob? beam)
        (let ((cause (event-cause beam)))
          (not (and (ly:stream-event? cause) (ly:in-event-class? cause 'tremolo-span-event))))))

#(define (ossia-jianpu-beam-draws-underlines? head)
   (let* ((stem (and (hashq-ref ossia-jianpu-beam-anchors head) (ly:grob-object head 'stem)))
          (beam (and (ly:grob? stem) (ly:grob-object stem 'beam))))
     (and (ossia-jianpu-rhythm-beam? beam)
          (not (ly:grob-property beam 'transparent #f))
          (ly:grob-property-data beam 'stencil))))

#(define (ossia-jianpu-number grob number alteration octave underlines dots)
   (let* ((digit (ossia-jianpu-digit grob number))
          (x (ly:stencil-extent digit X))
          (y (ly:stencil-extent digit Y))
          (accidental (ossia-jianpu-accidental alteration))
          (underline-base (and (> underlines 0) (ossia-jianpu-underline-base grob)))
          (lines (apply ly:stencil-add empty-stencil
                   (map (lambda (level)
                          (ossia-jianpu-underline (car x) (cdr x) underline-base level 1))
                        (iota underlines))))
          (lower-dot (if underline-base
                         (- underline-base 0.31 (* 0.27 (1- underlines)))
                         (- (car y) 0.28)))
          (points (map (lambda (i)
                         (let ((at (if (> octave 0)
                                       (+ (cdr y) 0.27 (* 0.29 i))
                                       (- lower-dot (* 0.29 i)))))
                           (ly:stencil-translate-axis (make-circle-stencil 0.095 0.02 #t) at Y)))
                       (iota (abs octave))))
          (with-alteration
            (if accidental
                (ly:stencil-combine-at-edge digit X LEFT
                  (ly:stencil-aligned-to
                    (grob-interpret-markup grob
                      (make-fontsize-markup -3 (make-musicglyph-markup accidental)))
                    Y CENTER)
                  0.12)
                digit))
          (with-dots
            (if (> dots 0)
                (ly:stencil-combine-at-edge with-alteration X RIGHT
                  (grob-interpret-markup grob (ossia-jianpu-dots dots)) 0.10)
                with-alteration)))
     ;; Local extents keep each note's spacing and selection independent of beam ink.
     (let* ((marks (if (and underline-base (ossia-jianpu-beam-draws-underlines? grob))
                       (ly:make-stencil '() (ly:stencil-extent lines X) (ly:stencil-extent lines Y))
                       lines))
            (shape (apply ly:stencil-add with-dots marks points))
            (ink (ly:stencil-extent shape X))
            (half-width (max (abs (car ink)) (abs (cdr ink)))))
       (ly:make-stencil (ly:stencil-expr shape)
         (cons (- half-width) half-width) (ly:stencil-extent shape Y)))))

#(define (ossia-jianpu-degree pitch key)
   (let* ((major (car key))
          (step (ly:pitch-notename pitch))
          (degree (modulo (- step major) 7))
          (wrap (if (< step major) 1 0))
          (octave (- (ly:pitch-octave pitch) wrap))
          (alteration (- (+ (list-ref ossia-jianpu-major step)
                            (* 2 (ly:pitch-alteration pitch)) (* wrap 12))
                         (cadr key) (list-ref ossia-jianpu-major degree))))
     (list degree alteration octave)))

#(define (ossia-jianpu-continuation-stencil grob rest? dots)
   (if rest?
       (ossia-jianpu-number grob "0" 0 0 0 dots)
       (let ((dash (ly:stencil-aligned-to
                     (ly:stencil-aligned-to
                       (grob-interpret-markup grob (make-simple-markup "–"))
                       X CENTER)
                     Y CENTER)))
         (if (> dots 0)
             (ly:stencil-combine-at-edge dash X RIGHT
               (grob-interpret-markup grob (ossia-jianpu-dots dots)) 0.10)
             dash))))

#(define (ossia-jianpu-rhythm-stencil grob digit alteration octave duration grace? slashed?)
   (let ((log (ly:duration-log duration)))
     (let ((stencil
             (ossia-jianpu-number grob digit alteration octave
               (max 0 (- log 2))
               (if (or grace? (>= log 2)) (ly:duration-dot-count duration) 0))))
       (if grace?
           (ly:stencil-scale
             (if slashed?
                 (ly:stencil-add stencil (make-line-stencil 0.13 -0.7 -0.45 0.7 0.4))
                 stencil)
             ossia-jianpu-grace-scale ossia-jianpu-grace-scale)
           stencil))))

#(define (ossia-jianpu-stem-anchor stem system)
   (let* ((heads (ly:grob-object stem 'note-heads))
          (rhythms (if (ly:grob-array? heads) heads (ly:grob-object stem 'rests))))
     (and (ly:grob-array? rhythms)
          (find (lambda (head) (and (eq? (ly:grob-system head) system)
                                   (hashq-ref ossia-jianpu-beam-anchors head)))
                (ly:grob-array->list rhythms)))))

#(define (ossia-jianpu-shared-beams left right)
   (let* ((left-beaming (ly:grob-property left 'beaming))
          (right-beaming (ly:grob-property right 'beaming))
          (outgoing (and (pair? left-beaming) (cdr left-beaming)))
          (incoming (and (pair? right-beaming) (car right-beaming)))
          (limit (min (ly:grob-property left 'max-beam-connect +inf.0)
                      (ly:grob-property right 'max-beam-connect +inf.0))))
     (if (and (list? outgoing) (list? incoming))
         (min (- (ly:grob-property left 'duration-log 2) 2)
              (- (ly:grob-property right 'duration-log 2) 2)
              (count (lambda (rank) (and (< (abs rank) limit) (memv rank outgoing))) incoming))
         0)))

#(define (ossia-jianpu-beam-notes stems system)
   (let loop ((stems stems) (heads (map (lambda (stem) (ossia-jianpu-stem-anchor stem system)) stems)))
     (if (null? stems)
         '()
         (let* ((head (car heads)) (next (and (pair? (cdr heads)) (cadr heads)))
                (anchor (and head (hashq-ref ossia-jianpu-beam-anchors head)))
                (right (and next (hashq-ref ossia-jianpu-beam-anchors next)))
                (levels (if head (- (ly:grob-property (car stems) 'duration-log 2) 2) 0))
                (joined (if (and anchor right (eq? (car anchor) (car right))
                                 (eq? (cadr anchor) (cadr right)))
                            (ossia-jianpu-shared-beams (car stems) (cadr stems))
                            0)))
           (cons (list head levels joined) (loop (cdr stems) (cdr heads)))))))

#(define (ossia-jianpu-beam-line beam system first last level)
   (let* ((first-anchor (hashq-ref ossia-jianpu-beam-anchors first))
          (last-anchor (hashq-ref ossia-jianpu-beam-anchors last))
          (scale (if (cadr first-anchor) ossia-jianpu-grace-scale 1))
          (beam-x (ly:grob-relative-coordinate beam system X))
          (left (car (ly:stencil-extent (ossia-jianpu-digit first (caddr first-anchor)) X)))
          (right (cdr (ly:stencil-extent (ossia-jianpu-digit last (caddr last-anchor)) X)))
          ;; System-relative Y would force staff spacing while computing its skyline.
          (common-y (ly:grob-common-refpoint first beam Y))
          (y (+ (- (ly:grob-relative-coordinate first common-y Y)
                   (ly:grob-relative-coordinate beam common-y Y))
                (* scale (ossia-jianpu-underline-base first)))))
     (ossia-jianpu-underline
       (+ (- (ly:grob-relative-coordinate first system X) beam-x) (* scale left))
       (+ (- (ly:grob-relative-coordinate last system X) beam-x) (* scale right))
       y level scale)))

#(define (ossia-jianpu-beam-stencil beam)
   (let ((stems (ly:grob-object beam 'stems)) (system (ly:grob-system beam)))
     (if (and (ly:grob-array? stems) (ly:grob? system) (ossia-jianpu-rhythm-beam? beam))
         (begin
           ;; Evaluating Beam.beaming assigns matching ranks to the two sides of each connection.
           (ly:grob-property beam 'beaming)
           (let* ((notes (ossia-jianpu-beam-notes (ly:grob-array->list stems) system))
                  (levels (fold (lambda (note max-levels) (max (cadr note) max-levels)) 0 notes)))
             (fold (lambda (level stencil)
                     (let loop ((remaining notes) (first #f) (stencil stencil))
                       (if (null? remaining)
                           stencil
                           (let* ((note (car remaining)) (head (car note))
                                  (start (or first (and (> (cadr note) level) head))))
                             (cond ((not start) (loop (cdr remaining) #f stencil))
                                   ((> (caddr note) level) (loop (cdr remaining) start stencil))
                                   (else (loop (cdr remaining) #f
                                           (ly:stencil-add stencil
                                             (ossia-jianpu-beam-line beam system start head level)))))))))
                   empty-stencil (iota levels))))
         empty-stencil)))

#(define (ossia-jianpu-power-of-two? n)
   (and (integer? n) (> n 0) (zero? (logand n (1- n)))))

#(define (ossia-jianpu-underlines-for-den den)
   (let loop ((d den) (u 0))
     (if (<= d 4) u (loop (quotient d 2) (1+ u)))))

#(define (ossia-jianpu-mmr-beats time-sig measure-len)
   (let* ((frac (and time-sig (time-signature->fraction time-sig)))
          (den (if (pair? frac) (cdr frac) 4))
          (len (if (and (number? measure-len) (> measure-len 0))
                   measure-len
                   (if (pair? frac) (/ (car frac) (cdr frac)) 1)))
          (preferred (if (and (ossia-jianpu-power-of-two? den) (>= den 4)) den 4)))
     (let loop ((candidates (cons preferred '(4 8 16 32))))
       (if (null? candidates)
           (cons 1 0)
           (let* ((d (car candidates))
                  (count (* len d)))
             (if (and (integer? count) (> count 0))
                 (cons (inexact->exact count) (ossia-jianpu-underlines-for-den d))
                 (loop (cdr candidates))))))))

#(define (ossia-jianpu-mmr-bounds grob)
   (let* ((left-bound (ly:spanner-bound grob LEFT))
          (right-bound (ly:spanner-bound grob RIGHT)))
     (if (and (ly:grob? left-bound) (ly:grob? right-bound))
         (let* ((refp (ly:grob-common-refpoint left-bound right-bound X))
                (base (ly:grob-relative-coordinate grob refp X))
                (pair (ly:grob-property grob 'spacing-pair '(break-alignment . break-alignment)))
                (ext-l (ly:paper-column::break-align-width left-bound (car pair)))
                (ext-r (ly:paper-column::break-align-width right-bound (cdr pair))))
           (cons (- (interval-end ext-l) base)
                 (- (interval-start ext-r) base)))
         (let ((orig (ly:multi-measure-rest::print grob)))
           (if (ly:stencil? orig) (ly:stencil-extent orig X) '(0 . 0))))))

#(define (ossia-jianpu-mmr-number-stencil grob)
   (let ((entry (hashq-ref ossia-jianpu-mmr-numbers (ly:grob-original grob))))
     (and entry
          (let* ((raw (car entry))
                 (clones (if (ly:grob? raw) (ly:spanner-broken-into raw) '()))
                 (num (if (pair? clones)
                          (or (find (lambda (clone)
                                      (eq? (ly:grob-system clone) (ly:grob-system grob)))
                                    clones)
                              (car clones))
                          raw))
                 (orig-stencil (cdr entry)))
            (and (ly:grob? num)
                 (not (null? (ly:grob-interfaces num)))
                 orig-stencil
                 (ly:grob-property num 'text #f)
                 (let ((stil (ly:unpure-call orig-stencil num)))
                   (and (ly:stencil? stil) (not (ly:stencil-empty? stil)) stil)))))))

#(define (ossia-jianpu-mmr-beat-xs grob n left right)
   (let* ((system (ly:grob-system grob))
          (left-bound (ly:spanner-bound grob LEFT))
          (right-bound (ly:spanner-bound grob RIGHT))
          (left-when (and (ly:grob? left-bound) (ly:grob-property left-bound 'when #f)))
          (right-when (and (ly:grob? right-bound) (ly:grob-property right-bound 'when #f)))
          (columns (and (ly:grob? system) (ly:grob-object system 'columns)))
          (span (max 0 (- right left)))
          (even (lambda ()
                  (map (lambda (i) (+ left (* (/ (+ i 0.5) n) span))) (iota n)))))
     (if (and (ly:moment? left-when) (ly:moment? right-when) (ly:grob-array? columns))
         (let* ((t0 (ly:moment-main left-when))
                (t1 (ly:moment-main right-when))
                (grob-x (ly:grob-relative-coordinate grob system X))
                (raw (filter-map
                       (lambda (col)
                         (let ((when (and (not (ly:grob-property col 'non-musical #f))
                                          (ly:grob-property col 'when #f))))
                           (and (ly:moment? when)
                                (zero? (ly:moment-grace when))
                                (let ((t (ly:moment-main when)))
                                  (and (>= t t0) (< t t1)
                                       (cons t (- (ly:grob-relative-coordinate col system X)
                                                  grob-x)))))))
                       (ly:grob-array->list columns)))
                (sorted (sort raw (lambda (a b) (< (car a) (car b)))))
                (cols (fold-right
                        (lambda (item acc)
                          (if (and (pair? acc) (= (car item) (caar acc)))
                              acc
                              (cons item acc)))
                        '()
                        sorted)))
           (if (or (null? cols) (<= t1 t0))
               (even)
               (let* ((anchors (append (if (> (caar cols) t0) (list (cons t0 left)) '())
                                       cols
                                       (list (cons t1 right))))
                      (x-at (lambda (ti)
                              (let loop ((rest anchors))
                                (let ((a (car rest)) (b (cadr rest)))
                                  (cond ((= ti (car a)) (cdr a))
                                        ((or (<= ti (car b)) (null? (cddr rest)))
                                         (if (= (car b) (car a))
                                             (cdr a)
                                             (+ (cdr a)
                                                (* (/ (- ti (car a)) (- (car b) (car a)))
                                                   (- (cdr b) (cdr a))))))
                                        (else (loop (cdr rest)))))))))
                 (map (lambda (i) (x-at (+ t0 (* (/ i n) (- t1 t0))))) (iota n)))))
         (even))))

#(define (ossia-jianpu-mmr-stencil grob time-sig measure-len)
   (let* ((count (ly:grob-property grob 'measure-count 1))
          (num-stil (ossia-jianpu-mmr-number-stencil grob))
          (attach-number
            (lambda (base)
              (if (and num-stil (ly:stencil? base) (not (ly:stencil-empty? base)))
                  (let* ((x (ly:stencil-extent base X))
                         (center (/ (+ (car x) (cdr x)) 2))
                         (centered (ly:stencil-translate-axis
                                     (ly:stencil-aligned-to num-stil X CENTER)
                                     center X)))
                    (ly:stencil-combine-at-edge base Y UP centered 0.45))
                  base))))
     (if (> count 1)
         (attach-number (ly:multi-measure-rest::print grob))
         (let* ((beats (ossia-jianpu-mmr-beats time-sig measure-len))
                (n (car beats))
                (underlines (cdr beats))
                (digit (ossia-jianpu-number grob "0" 0 0 underlines 0))
                (bounds (ossia-jianpu-mmr-bounds grob))
                (pad (ly:grob-property grob 'bound-padding 0.5))
                (left (+ (car bounds) pad))
                (right (- (cdr bounds) pad))
                (xs (ossia-jianpu-mmr-beat-xs grob n left right))
                (row (apply ly:stencil-add empty-stencil
                       (map (lambda (x) (ly:stencil-translate-axis digit x X)) xs))))
           (attach-number row)))))

#(define (ossia-jianpu-mmr-pure-height grob start end)
   (if (> (ly:grob-property grob 'measure-count 1) 1)
       '(-1.0 . 3.5)
       '(-0.85 . 0.85)))

#(define (ossia-jianpu-ink x y)
   (if ossia-jianpu-svg
       (ly:make-stencil `(url-link "ossia:JianpuStaff:-1:-1:-1" ,x ,y) x y)
       (ly:make-stencil '() x y)))

#(define (ossia-jianpu-lane-offset staff lane)
   ;; Lane extents accumulate during translation. Position callbacks use the final spacing.
   (let loop ((lanes (vector-ref staff 1)) (offset 0))
     (let ((current (car lanes)))
       (if (eq? lane current)
           offset
           (loop (cdr lanes)
                 (- offset (max 6.5 (+ 3 (- (vector-ref current 1))
                                        (vector-ref (cadr lanes) 2)))))))))

#(define (ossia-jianpu-staff-extent data)
   (let loop ((lanes (vector-ref data 1)) (low 0) (high 0))
     (if (null? lanes)
         (cons low high)
         (let* ((lane (car lanes))
                (offset (ossia-jianpu-lane-offset data lane)))
           (loop (cdr lanes)
                 (min low (+ offset (vector-ref lane 1)))
                 (max high (+ offset (vector-ref lane 2))))))))

#(define (ossia-jianpu-bar-extent data)
   (let ((lanes (vector-ref data 1)))
     (cons (if (null? lanes) -1.4
               (min -1.4 (- (ossia-jianpu-lane-offset data (last lanes)) 1.1)))
           1.4)))

#(define (ossia-jianpu-staff context)
   (let ((data (vector #f '() ossia-jianpu-default-key #f)))
     (hashq-set! ossia-jianpu-staves context data)
     (make-engraver
       (listeners
         ((key-change-event engraver event)
          (let ((key (ossia-jianpu-key event)))
            (cond ((not key) (ossia-jianpu-reject event "a key outside standard major/minor"))
                  ((and (or (vector-ref data 3)
                            (> (ly:moment-main (ly:context-current-moment context)) 0))
                        (not (equal? key (vector-ref data 2))))
                   (ossia-jianpu-reject event "a key change"))
                  (else
                    (vector-set! data 2 key)
                    (vector-set! data 3 #t))))))
       (acknowledgers
         ((staff-symbol-interface engraver grob source)
          (vector-set! data 0 grob)
          (ly:grob-set-property! grob 'stencil
            (lambda (piece)
              (let* ((original (ly:staff-symbol::print piece))
                     (x (ly:stencil-extent original X))
                     (lanes (ossia-jianpu-staff-extent data)))
                (ossia-jianpu-ink x (cons (- (car lanes) 2) (+ (cdr lanes) 2)))))))
         ((bar-line-interface engraver grob source)
          (ly:grob-set-property! grob 'bar-extent
            (lambda (piece) (ossia-jianpu-bar-extent data))))
         ((time-signature-interface engraver grob source)
          (let ((first? (zero? (ly:moment-main (ly:context-current-moment context)))))
            (when first?
              (ly:grob-set-property! grob 'stencil
                (lambda (piece)
                  (let* ((key (vector-ref data 2))
                         (accidental (ossia-jianpu-accidental (list-ref key 4)))
                         (label (make-concat-markup
                                  (append (list (make-simple-markup (list-ref key 2))
                                                (make-simple-markup (list-ref key 3)))
                                          (if accidental (list (make-musicglyph-markup accidental)) '())))))
                    (ly:stencil-combine-at-edge
                      (ly:time-signature::print piece) X LEFT
                      (ly:stencil-aligned-to (grob-interpret-markup piece label) Y CENTER)
                      0.7)))))))))))

#(define (ossia-jianpu-voice context)
   (let ((heads '()) (rest #f) (pending '()) (staff #f) (lane #f)
         (home (ly:context-find context 'Staff)) (tuplet-scale #f)
         (mmrs '()) (step-mmr #f))
     (define (register! event)
       (let* ((target (ly:context-find context 'Staff))
              (data (hashq-ref ossia-jianpu-staves target)))
         (when (and target home (not (eq? target home))
                    (let ((parent (ly:context-parent target)))
                      (not (and (eq? parent (ly:context-parent home))
                                (eq? (ly:context-name parent) 'PianoStaff)))))
           (ossia-jianpu-reject event "a staff change outside the same PianoStaff"))
         (when (and data (not (eq? data staff)))
           (set! staff data)
           (let* ((lanes (vector-ref staff 1))
                  (known (find (lambda (candidate) (eq? context (vector-ref candidate 0))) lanes)))
             (set! lane (or known (vector context 0 0)))
             (unless known
               (vector-set! staff 1 (append lanes (list lane))))))))
     (define (grace?) (not (zero? (ly:moment-grace (ly:context-current-moment context)))))
     (define (event-duration engraver event)
       (register! event)
       (let* ((now (ly:context-current-moment context))
              (duration (ly:event-property event 'duration))
              (scale (ly:duration-scale duration))
              (log (ly:duration-log duration)))
         (cond
           ((or (not (= scale (or tuplet-scale 1)))
                (< log 0)
                (> (ly:duration-dot-count duration) 3))
            (ossia-jianpu-reject event "a scaled or uncommon written duration"))
           ((and (< log 2) (not (grace?)))
            (let* ((length (/ (ly:moment-main (ly:duration->moment duration)) scale))
                   (start (ly:moment-main now))
                   (rest? (ly:in-event-class? event 'rest-event))
                   (tail (modulo (* 32 length) 8))
                   (steps (iota (1- (ceiling (* 4 length))) 1)))
              (for-each
                (lambda (step)
                  (let ((at (+ start (* scale (/ step 4)))))
                    (unless (assv at pending)
                      (set! pending
                        (acons at (list staff lane rest?
                                        (if (= step (last steps))
                                            (case tail ((4) 1) ((6) 2) ((7) 3) (else 0))
                                            0)) pending))
                      (ly:context-schedule-moment context (ly:make-moment at)))))
                steps))))))
     (make-engraver
       (listeners
         ((tuplet-span-event engraver event)
          (if (= (ly:event-property event 'span-direction) START)
              (if tuplet-scale
                  (ossia-jianpu-reject event "nested tuplets")
                  (set! tuplet-scale (/ (ly:event-property event 'numerator)
                                        (ly:event-property event 'denominator))))
              (set! tuplet-scale #f)))
         (note-event . event-duration)
         (rest-event . event-duration)
         ((multi-measure-rest-event engraver event)
          (register! event)))
       ((process-music engraver)
        (let* ((now (ly:moment-main (ly:context-current-moment context)))
               (next (and (not (grace?)) (assv now pending))))
          (when next
            (let* ((grob (ly:engraver-make-grob engraver 'NoteName '()))
                   (spec (cdr next))
                   (start-staff (list-ref spec 0))
                   (start-lane (list-ref spec 1)))
              (ly:grob-set-parent! grob X (ly:context-property context 'currentMusicalColumn))
              (ly:grob-set-parent! grob Y (vector-ref start-staff 0))
              (ly:grob-set-property! grob 'Y-offset
                (lambda (piece) (ossia-jianpu-lane-offset start-staff start-lane)))
              (ly:grob-set-property! grob 'extra-spacing-width '(-0.3 . 0.7))
              (ly:grob-set-property! grob 'stencil
                (lambda (piece)
                  (ossia-jianpu-continuation-stencil piece (list-ref spec 2) (list-ref spec 3)))))
            (set! pending (assv-remove! pending now)))))
       (acknowledgers
         ((note-head-interface engraver grob source)
          (let* ((event (ly:grob-property grob 'cause))
                 (pitch (ly:event-property event 'pitch #f)))
            (when (and staff (ly:pitch? pitch))
              (apply (lambda (degree alteration octave)
                       (let* ((duration (ly:event-property event 'duration))
                              (digit (number->string (1+ degree)))
                              (grace (grace?))
                              (slashed (and grace (equal? "grace"
                                         (assq-ref (ly:context-grob-definition context 'Flag)
                                                   'stroke-style)))))
                         (unless (memv alteration '(-2 -1 0 1 2))
                           (ossia-jianpu-reject event "a microtonal or unusually spelled pitch"))
                         (ly:grob-set-property! grob 'stencil
                           (lambda (head)
                             (ossia-jianpu-rhythm-stencil head digit
                               alteration octave duration grace slashed)))
                         (set! heads (cons (list pitch grob digit) heads))))
                     (ossia-jianpu-degree pitch (vector-ref staff 2))))))
         ((rest-interface engraver grob source)
          (unless (grob::has-interface grob 'multi-measure-rest-interface)
            (let* ((event (ly:grob-property grob 'cause))
                   (duration (ly:event-property event 'duration))
                   (grace (grace?)))
              (ly:grob-set-property! grob 'stencil
                (lambda (piece) (ossia-jianpu-rhythm-stencil piece "0" 0 0 duration grace #f)))
              (set! rest grob))))
         ((multi-measure-rest-interface engraver grob source)
          (when (not staff) (register! (ly:grob-property grob 'cause)))
          (when (and staff lane)
            (let* ((target staff)
                   (voice-lane lane)
                   (time-sig (ly:context-property context 'timeSignature '(4 . 4)))
                   (measure-len (ly:context-property context 'measureLength 1))
                   (beats (ossia-jianpu-mmr-beats time-sig measure-len))
                   (orig-min (ly:grob-property-data grob 'minimum-length))
                   (orig-stencil (ly:grob-property-data grob 'stencil)))
              (set! step-mmr grob)
              (set! mmrs (cons (cons grob voice-lane) mmrs))
              (when orig-stencil
                (ly:grob-set-property! grob 'stencil
                  (lambda (piece) (ossia-jianpu-mmr-stencil piece time-sig measure-len))))
              (ly:grob-set-property! grob 'Y-offset
                (lambda (piece) (ossia-jianpu-lane-offset target voice-lane)))
              (ly:grob-set-property! grob 'minimum-length
                (lambda (piece)
                  (let ((base (if (procedure? orig-min) (orig-min piece) orig-min)))
                    (max (if (number? base) base 0)
                         (if (> (ly:grob-property piece 'measure-count 1) 1)
                             6.0
                             (+ (* (car beats) (if (> (cdr beats) 0) 1.85 2.15)) 1.6)))))))))
         ((multi-measure-rest-number-interface engraver grob source)
          (let* ((parent (ly:grob-parent grob X))
                 (owner (if (and (ly:grob? parent)
                                 (grob::has-interface parent 'multi-measure-rest-interface))
                            parent
                            step-mmr)))
            (when owner
              (hashq-set! ossia-jianpu-mmr-numbers owner
                (cons grob (ly:grob-property-data grob 'stencil)))
              (ly:grob-set-property! grob 'stencil #f)))))
       ((process-acknowledged engraver)
        (when (and staff lane)
          (let* ((target staff)
                 (voice-lane lane)
                 (count (length heads))
                 (grace (grace?))
                 (step (if grace 1.6 2.5))
                 (height (* step (max 0 (1- count))))
                 (top (if grace 1.35 0))
                 (first-lane? (eq? lane (car (vector-ref staff 1))))
                 (base (if first-lane? top (- top height)))
                 (ordered (sort heads (lambda (a b) (ly:pitch<? (car a) (car b))))))
            (vector-set! lane 1 (min (vector-ref lane 1) base))
            (vector-set! lane 2 (max (vector-ref lane 2) (+ base height)))
            ;; Use the head at the lane's single-note height when a chord is stacked.
            (let ((anchor (if rest (list rest "0")
                              (and (pair? ordered) (cdr (if first-lane? (car ordered) (last ordered)))))))
              (when anchor
                (hashq-set! ossia-jianpu-beam-anchors (car anchor) (list lane grace (cadr anchor)))))
            (for-each
              (lambda (head i)
                (let ((position (+ base (* step i))))
                  (ly:grob-set-property! (cadr head) 'staff-position
                    (lambda (piece)
                      (* 2 (+ position (ossia-jianpu-lane-offset target voice-lane)))))))
              ordered
              (iota count))
            (when rest
              (ly:grob-set-property! rest 'Y-offset
                (lambda (piece) (+ top (ossia-jianpu-lane-offset target voice-lane))))))))
       ((stop-translation-timestep engraver)
        (set! heads '())
        (set! rest #f)
        (set! step-mmr #f))
       ((finalize engraver)
        (for-each
          (lambda (entry)
            (when (and (cdr entry) (> (ly:grob-property (car entry) 'measure-count 1) 1))
              (vector-set! (cdr entry) 2 (max (vector-ref (cdr entry) 2) 2.2))))
          mmrs)))))

#(define (ossia-jianpu-score context)
   (make-engraver
     (acknowledgers
       ((staff-symbol-interface engraver grob source)
        (unless (eq? (ly:context-name (ly:translator-context source)) 'Staff)
          (ossia-jianpu-reject #f "a staff other than a pitched Staff context"))))))

\paper {
  markup-system-spacing.padding = #2
}

\layout {
  \context {
    \Score
    \consists #ossia-jianpu-score
  }
  \context {
    \Staff
    \consists #ossia-jianpu-staff
    \remove Ledger_line_engraver
    \remove Note_collision_engraver
    \remove Rest_collision_engraver
    \remove Merge_mmrest_numbers_engraver
    \override Clef.stencil = ##f
    \override OttavaBracket.stencil = ##f
    \override KeySignature.stencil = ##f
    \override KeyCancellation.stencil = ##f
    \override Accidental.stencil = ##f
    \override AccidentalCautionary.stencil = ##f
    \override BarLine.space-alist.first-note = #'(semi-shrink-space . 2.0)
    \override BarLine.space-alist.next-note = #'(semi-fixed-space . 2.0)
    \override TimeSignature.style = #'numbered
  }
  \context {
    \Voice
    \consists #ossia-jianpu-voice
    \override NoteHead.X-offset = #0
    \override NoteHead.extra-spacing-height = #'(0 . 0)
    \override NoteHead.stem-attachment = #'(0 . 0)
    \override Rest.X-extent = #ly:grob::stencil-width
    \override Rest.Y-extent = #grob::always-Y-extent-from-stencil
    \override MultiMeasureRest.expand-limit = #1
    \override MultiMeasureRest.voiced-position = #0
    \override MultiMeasureRest.staff-position = #0
    \override MultiMeasureRest.Y-extent = #(ly:make-unpure-pure-container ly:grob::stencil-height ossia-jianpu-mmr-pure-height)
    \override MultiMeasureRestScript.staff-padding = ##f
    \override MultiMeasureRestScript.padding = #0.45
    \override MultiMeasureRestText.staff-padding = ##f
    \override Stem.transparent = ##t
    \override Beam.transparent = ##f
    \override Beam.stencil = #ossia-jianpu-beam-stencil
    \override Flag.transparent = ##t
    \override Dots.transparent = ##t
    \override TupletBracket.bracket-visibility = ##t
    \override TupletNumber.text =
      #(lambda (grob)
         (let ((cause (event-cause grob)))
           (if (and (= (ly:event-property cause 'numerator) 2)
                    (= (ly:event-property cause 'denominator) 3))
               (tuplet-number::calc-denominator-text grob)
               (tuplet-number::calc-fraction-text grob))))
  }
}
