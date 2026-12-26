target datalayout = "e-m:e-p:32:32-i1:32-i8:8-i16:16-i32:32-i64:64-f16:16-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%"class.RWStructuredBuffer<float>" = type { float }
%dx.types.ResBind = type { i32, i32, i32, i8 }
%dx.types.Handle = type { i8* }
%dx.types.ResourceProperties = type { i32, i32 }

@bones.0 = internal unnamed_addr constant [6 x half] [half 0xH3800, half 0xH3400, half 0xH3400, half 0xH3C00, half 0xH0000, half 0xH0000], align 2
@bones.1 = internal unnamed_addr constant [2 x i32] [i32 1, i32 0], align 4
@bones.2 = internal unnamed_addr constant [6 x float] [float 1.000000e+00, float 2.000000e+00, float 3.000000e+00, float 4.000000e+00, float 5.000000e+00, float 6.000000e+00], align 4
@scales = internal unnamed_addr constant [3 x float] [float 1.000000e+00, float 2.000000e+00, float 4.000000e+00], align 4
@kernel = internal unnamed_addr constant [6 x float] [float 0.000000e+00, float 1.000000e+00, float 1.000000e+00, float 0.000000e+00, float 1.000000e+00, float 1.000000e+00], align 4

; Function Attrs: nounwind readnone
declare i32 @dx.op.threadId.i32(i32, i32) #0

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.createHandleFromBinding(i32, %dx.types.ResBind, i32, i1) #0

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.annotateHandle(i32, %dx.types.Handle, %dx.types.ResourceProperties) #0

; Function Attrs: nounwind
declare void @dx.op.rawBufferStore.f32(i32, %dx.types.Handle, i32, i32, float, float, float, float, i8, i32) #1

define void @search() {
  %1 = alloca [4 x float], align 4
  %2 = alloca [2 x float], align 4
  %3 = call %dx.types.Handle @dx.op.createHandleFromBinding(i32 217, %dx.types.ResBind { i32 0, i32 0, i32 0, i8 1 }, i32 0, i1 false)  ; CreateHandleFromBinding(bind,index,nonUniformIndex)
  %4 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %3, %dx.types.ResourceProperties { i32 4620, i32 4 })  ; AnnotateHandle(res,props)
  %5 = call i32 @dx.op.threadId.i32(i32 93, i32 0)  ; ThreadId(component)
  %6 = call i32 @dx.op.threadId.i32(i32 93, i32 1)  ; ThreadId(component)
  %7 = icmp eq i32 %5, 0
  br i1 %7, label %8, label %13

; <label>:8                                       ; preds = %0
  %9 = getelementptr [4 x float], [4 x float]* %1, i32 0, i32 0
  store float 1.000000e+00, float* %9, align 4
  %10 = getelementptr [4 x float], [4 x float]* %1, i32 0, i32 1
  store float 2.000000e+00, float* %10, align 4
  %11 = getelementptr [4 x float], [4 x float]* %1, i32 0, i32 2
  store float 3.000000e+00, float* %11, align 4
  %12 = getelementptr [4 x float], [4 x float]* %1, i32 0, i32 3
  store float 4.000000e+00, float* %12, align 4
  br label %18

; <label>:13                                      ; preds = %0
  %14 = getelementptr [4 x float], [4 x float]* %1, i32 0, i32 0
  store float 5.000000e+00, float* %14, align 4
  %15 = getelementptr [4 x float], [4 x float]* %1, i32 0, i32 1
  store float 6.000000e+00, float* %15, align 4
  %16 = getelementptr [4 x float], [4 x float]* %1, i32 0, i32 2
  store float 7.000000e+00, float* %16, align 4
  %17 = getelementptr [4 x float], [4 x float]* %1, i32 0, i32 3
  store float 8.000000e+00, float* %17, align 4
  br label %18

; <label>:18                                      ; preds = %13, %8
  %19 = getelementptr [2 x float], [2 x float]* %2, i32 0, i32 0
  store float 1.000000e+00, float* %19, align 4
  %20 = getelementptr [2 x float], [2 x float]* %2, i32 0, i32 1
  store float 2.000000e+00, float* %20, align 4
  br label %21

; <label>:21                                      ; preds = %37, %18
  %22 = phi i32 [ 0, %18 ], [ %38, %37 ]
  %23 = icmp ult i32 %22, %6
  br i1 %23, label %37, label %24

; <label>:24                                      ; preds = %21
  %25 = mul i32 8, %5
  %26 = urem i32 %5, 2
  %27 = urem i32 %6, 3
  %28 = mul i32 %26, 3
  %29 = add i32 %28, %27
  %30 = getelementptr [6 x half], [6 x half]* @bones.0, i32 0, i32 %29
  %31 = load half, half* %30, align 2
  %32 = fpext half %31 to float
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %4, i32 %25, i32 0, float %32, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %33 = add i32 %25, 1
  %34 = getelementptr [2 x i32], [2 x i32]* @bones.1, i32 0, i32 %26
  %35 = load i32, i32* %34, align 4
  %36 = icmp ne i32 %35, 0
  br i1 %36, label %39, label %46

; <label>:37                                      ; preds = %21
  store float 3.000000e+00, float* %19, align 4
  store float 4.000000e+00, float* %20, align 4
  %38 = add i32 %22, 1
  br label %21

; <label>:39                                      ; preds = %24
  %40 = urem i32 %6, 2
  %41 = urem i32 %5, 3
  %42 = mul i32 %40, 3
  %43 = add i32 %42, %41
  %44 = getelementptr [6 x float], [6 x float]* @bones.2, i32 0, i32 %43
  %45 = load float, float* %44, align 4
  br label %49

; <label>:46                                      ; preds = %24
  %47 = getelementptr [3 x float], [3 x float]* @scales, i32 0, i32 %27
  %48 = load float, float* %47, align 4
  br label %49

; <label>:49                                      ; preds = %46, %39
  %50 = phi float [ %45, %39 ], [ %48, %46 ]
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %4, i32 %33, i32 0, float %50, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %51 = add i32 %25, 2
  %52 = add i32 %5, %6
  %53 = urem i32 %52, 3
  %54 = mul i32 %53, 2
  %55 = add i32 %54, 1
  %56 = getelementptr [6 x float], [6 x float]* @kernel, i32 0, i32 %55
  %57 = load float, float* %56, align 4
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %4, i32 %51, i32 0, float %57, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %58 = add i32 %25, 3
  %59 = urem i32 %6, 4
  %60 = getelementptr [4 x float], [4 x float]* %1, i32 0, i32 %59
  %61 = load float, float* %60, align 4
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %4, i32 %58, i32 0, float %61, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %62 = add i32 %25, 4
  %63 = urem i32 %6, 2
  %64 = getelementptr [2 x float], [2 x float]* %2, i32 0, i32 %63
  %65 = load float, float* %64, align 4
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %4, i32 %62, i32 0, float %65, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %66 = add i32 %25, 5
  %67 = mul i32 %63, 3
  %68 = getelementptr [6 x half], [6 x half]* @bones.0, i32 0, i32 %67
  %69 = load half, half* %68, align 2
  %70 = add i32 %67, 1
  %71 = getelementptr [6 x half], [6 x half]* @bones.0, i32 0, i32 %70
  %72 = load half, half* %71, align 2
  %73 = add i32 %67, 2
  %74 = getelementptr [6 x half], [6 x half]* @bones.0, i32 0, i32 %73
  %75 = load half, half* %74, align 2
  %76 = getelementptr [2 x i32], [2 x i32]* @bones.1, i32 0, i32 %63
  %77 = load i32, i32* %76, align 4
  %78 = icmp ne i32 %77, 0
  %79 = getelementptr [6 x float], [6 x float]* @bones.2, i32 0, i32 %67
  %80 = load float, float* %79, align 4
  br i1 %78, label %81, label %82

; <label>:81                                      ; preds = %49
  br label %86

; <label>:82                                      ; preds = %49
  %83 = fadd fast half %69, %72
  %84 = fadd fast half %83, %75
  %85 = fpext half %84 to float
  br label %86

; <label>:86                                      ; preds = %82, %81
  %87 = phi float [ %80, %81 ], [ %85, %82 ]
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %4, i32 %66, i32 0, float %87, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %88 = add i32 %25, 6
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %4, i32 %88, i32 0, float 1.000000e+00, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!8}

!0 = !{!"slag"}
!1 = !{i32 1, i32 6}
!2 = !{i32 1, i32 8}
!3 = !{!"cs", i32 6, i32 6}
!4 = !{null, !5, null, null}
!5 = !{!6}
!6 = !{i32 0, %"class.RWStructuredBuffer<float>"* undef, !"o", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !7}
!7 = !{i32 1, i32 4}
!8 = !{void ()* @search, !"search", null, !4, !9}
!9 = !{i32 0, i64 8388656, i32 4, !10}
!10 = !{i32 4, i32 1, i32 1}
