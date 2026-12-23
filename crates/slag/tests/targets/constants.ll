target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%"class.RWStructuredBuffer<float>" = type { float }
%globalParams = type { [5 x i32] }
%dx.types.Handle = type { i8* }
%dx.types.CBufRet.f32 = type { float, float, float, float }
%dx.types.CBufRet.i32 = type { i32, i32, i32, i32 }

; Function Attrs: nounwind readnone
declare i32 @dx.op.threadId.i32(i32, i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #1

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.f32 @dx.op.cbufferLoadLegacy.f32(i32, %dx.types.Handle, i32) #1

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32, %dx.types.Handle, i32) #1

; Function Attrs: nounwind
declare void @dx.op.bufferStore.f32(i32, %dx.types.Handle, i32, i32, float, float, float, float, i8) #2

define void @compute_main() {
  %1 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 2, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %2 = alloca float, align 4
  %3 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %4 = call i32 @dx.op.threadId.i32(i32 93, i32 0)  ; ThreadId(component)
  %5 = call %dx.types.CBufRet.f32 @dx.op.cbufferLoadLegacy.f32(i32 59, %dx.types.Handle %1, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %6 = extractvalue %dx.types.CBufRet.f32 %5, 2
  %7 = call %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32 59, %dx.types.Handle %1, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %8 = extractvalue %dx.types.CBufRet.i32 %7, 0
  %9 = extractvalue %dx.types.CBufRet.i32 %7, 1
  %10 = extractvalue %dx.types.CBufRet.i32 %7, 3
  %11 = sitofp i32 %8 to float
  %12 = fdiv fast float %6, %11
  store float %12, float* %2, align 4
  br label %13

; <label>:13                                      ; preds = %19, %0
  %14 = phi float [ 0.000000e+00, %0 ], [ %23, %19 ]
  %15 = phi i32 [ 0, %0 ], [ %24, %19 ]
  %16 = icmp slt i32 %15, %8
  br i1 %16, label %19, label %17

; <label>:17                                      ; preds = %13
  %18 = icmp ne i32 %9, 0
  br i1 %18, label %25, label %27

; <label>:19                                      ; preds = %13
  %20 = sitofp i32 %15 to float
  %21 = load float, float* %2, align 4
  %22 = fmul fast float %20, %21
  %23 = fadd fast float %14, %22
  %24 = add i32 %15, 1
  br label %13

; <label>:25                                      ; preds = %17
  %26 = fmul fast float %14, 5.000000e-01
  br label %27

; <label>:27                                      ; preds = %25, %17
  %28 = phi float [ %14, %17 ], [ %26, %25 ]
  switch i32 %10, label %32 [
    i32 0, label %29
    i32 1, label %30
  ]

; <label>:29                                      ; preds = %27
  br label %34

; <label>:30                                      ; preds = %27
  %31 = fadd fast float %28, 1.000000e+00
  br label %34

; <label>:32                                      ; preds = %27
  %33 = fsub fast float -0.000000e+00, %28
  br label %34

; <label>:34                                      ; preds = %32, %30, %29
  %35 = phi float [ %28, %29 ], [ %31, %30 ], [ %33, %32 ]
  %36 = call %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32 59, %dx.types.Handle %1, i32 1)  ; CBufferLoadLegacy(handle,regIndex)
  %37 = extractvalue %dx.types.CBufRet.i32 %36, 0
  %38 = and i32 %37, 7
  %39 = uitofp i32 %38 to float
  %40 = fadd fast float %35, %39
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %3, i32 %4, i32 0, float %40, float undef, float undef, float undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!10}

!0 = !{!"slag"}
!1 = !{i32 1, i32 0}
!2 = !{i32 1, i32 8}
!3 = !{!"cs", i32 6, i32 0}
!4 = !{null, !5, !8, null}
!5 = !{!6}
!6 = !{i32 0, %"class.RWStructuredBuffer<float>"* undef, !"result", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !7}
!7 = !{i32 1, i32 4}
!8 = !{!9}
!9 = !{i32 0, %globalParams* undef, !"globalParams", i32 0, i32 0, i32 1, i32 20, null}
!10 = !{void ()* @compute_main, !"compute_main", null, !4, !11}
!11 = !{i32 0, i64 16, i32 4, !12}
!12 = !{i32 8, i32 1, i32 1}
