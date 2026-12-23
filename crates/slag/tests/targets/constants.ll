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
  %2 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %3 = call i32 @dx.op.threadId.i32(i32 93, i32 0)  ; ThreadId(component)
  %4 = call %dx.types.CBufRet.f32 @dx.op.cbufferLoadLegacy.f32(i32 59, %dx.types.Handle %1, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %5 = extractvalue %dx.types.CBufRet.f32 %4, 2
  %6 = call %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32 59, %dx.types.Handle %1, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %7 = extractvalue %dx.types.CBufRet.i32 %6, 0
  %8 = extractvalue %dx.types.CBufRet.i32 %6, 1
  %9 = extractvalue %dx.types.CBufRet.i32 %6, 3
  %10 = sitofp i32 %7 to float
  %11 = fdiv fast float %5, %10
  br label %12

; <label>:12                                      ; preds = %18, %0
  %13 = phi float [ 0.000000e+00, %0 ], [ %21, %18 ]
  %14 = phi i32 [ 0, %0 ], [ %22, %18 ]
  %15 = icmp slt i32 %14, %7
  br i1 %15, label %18, label %16

; <label>:16                                      ; preds = %12
  %17 = icmp ne i32 %8, 0
  br i1 %17, label %23, label %25

; <label>:18                                      ; preds = %12
  %19 = sitofp i32 %14 to float
  %20 = fmul fast float %19, %11
  %21 = fadd fast float %13, %20
  %22 = add i32 %14, 1
  br label %12

; <label>:23                                      ; preds = %16
  %24 = fmul fast float %13, 5.000000e-01
  br label %25

; <label>:25                                      ; preds = %23, %16
  %26 = phi float [ %13, %16 ], [ %24, %23 ]
  switch i32 %9, label %30 [
    i32 0, label %27
    i32 1, label %28
  ]

; <label>:27                                      ; preds = %25
  br label %32

; <label>:28                                      ; preds = %25
  %29 = fadd fast float %26, 1.000000e+00
  br label %32

; <label>:30                                      ; preds = %25
  %31 = fsub fast float -0.000000e+00, %26
  br label %32

; <label>:32                                      ; preds = %30, %28, %27
  %33 = phi float [ %26, %27 ], [ %29, %28 ], [ %31, %30 ]
  %34 = call %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32 59, %dx.types.Handle %1, i32 1)  ; CBufferLoadLegacy(handle,regIndex)
  %35 = extractvalue %dx.types.CBufRet.i32 %34, 0
  %36 = and i32 %35, 7
  %37 = uitofp i32 %36 to float
  %38 = fadd fast float %33, %37
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %2, i32 %3, i32 0, float %38, float undef, float undef, float undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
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
